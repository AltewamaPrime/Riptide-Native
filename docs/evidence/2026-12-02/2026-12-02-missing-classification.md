# Missing-import classification after xmem

- Date: 2026-12-02
- Command: `cargo run --release -p riptide-loader --example run -- --exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe --cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind3 --no-entry`
- Mode: bind-only. No title entry point, no title TLS callback, no title code.
- Result: main **13 HLE / 477 host / 72 title / 25 missing**; all four title DLLs at
  **0 missing**. The first missing is `d3d12_xs.dll!D3D12ConfigureVirtualMemoryX`.
- Baseline before `xmem`: `2026-12-02-loader-bind-only.md` (1 HLE / 476 host / 72 title
  / 38 missing).

The scoreboard is imports bound to a real implementation, not imports silenced. None of
the 25 below is a stub. Each has a working reference in the translator, and each is
deferred for a named reason. `accept` remains the only deliberate failure in the whole
image (loud stub, ADR 0006) and it is bound, not missing.

## Bound this pass

| imports | route | evidence |
|---|---|---|
| 12 main `xmem.dll` names + 1 in `XboxBvhBuilder` + 2 in `Bink2Scarlett` | HLE over `riptide_mem` | `crates/riptide-loader/src/hle/xmem.rs`; claims in `src/bind.rs` |
| `d3d12_xs.dll!D3D12SerializeVersionedRootSignature` (main and `XboxBvhBuilder`) | checked host alias to `d3d12.dll` | `HOST_ALIASES` in `src/boot.rs`; claim in `src/bind.rs` |

`D3D12SerializeVersionedRootSignature` is a pure serializer: it takes the versioned
root-signature description and returns two `ID3DBlob`s. It creates no device, owns no
console handle, and the PC export is the same documented function. It is routed as
`Host`, not HLE, and carries a signature claim. If the first live run disagrees, the
fault names it and it moves to an owned implementation.

## Remaining 25: all implementable, none a stub

| DLL | symbols | count | reference | owner / why deferred |
|---|---|---:|---|---|
| `AcpHal.dll` | `AcpHalCreate`, `AcpHalAllocateShapeContexts`, `AcpHalReleaseShapeContexts`, `ApuAlloc`, `ApuCreateHeap`, `ApuFree`, `ApuIsVirtualAddressValid`, `ApuMapApuAddress`, `ApuMapVirtualAddress` | 9 | `victory-hle/src/modules/audio.rs` | N1 audio. Needs the shape/heap model; a fake success would mislead the title's audio init. |
| `chad.dll` | `XDspActivate`, `XDspDeactivate`, `XDspConnectWithMaximumStreamLimit`, `XDspDisconnect`, `XDspSubmitCommand` | 5 | `victory-hle/src/modules/dsp.rs` | N1 audio DSP. Command submission needs a real queue/consumer. |
| `xapu.dll` | `XApuConnect`, `XApuDisconnect`, `XApuEnqueueCommand`, `XApuDequeueResult`, `XApuGetResultCount` | 5 | `victory-hle/src/modules/apu.rs` | N1 audio. Same queue/consumer dependency as `chad`. |
| `d3d12_xs.dll` | `D3D12ConfigureVirtualMemoryX`, `D3D12XboxCreateDevice` | 2 | `victory-hle/src/modules/d3d12x.rs` (`device::configure_virtual_memory`, `device::create`) | N1/N3 renderer. These create/configure the device; there is nothing honest to return before the renderer exists. |
| `xg_xs.dll` | `XGCreateTextureComputer`, `XGSuggestSwizzleMode` | 2 | `victory-hle/src/modules/xg.rs` | N1/N3 resource model. Swizzle advice is only meaningful with the texture layout it describes. |
| `GameInput.dll` | `#1` = `GameInputCreate` | 1 | `victory-hle/src/modules/gameinput.rs` | Implementable independently of the renderer, but it is a COM object graph (device/reading/aggregate vtables), not a function. Deferred until the boot fault list proves input is reached. |
| `XCRDAPI.dll` | `DStorageGetFactory` | 1 | `victory-hle/src/modules/dstorage.rs` | N2/N4 streaming. The factory hands out DirectStorage queues; a null or fake factory changes the title's I/O path. |

Totals: 9 + 5 + 5 + 2 + 2 + 1 + 1 = 25.

## Rules this record fixes

1. **No symbol moves off the missing list without a route and a claim.** HLE needs a
   `SignatureClaim`; a host alias needs one too and a named host export; title imports
   resolve only from the mapped title module.
2. **No "return success" stub for a missing console API.** A fake success in audio,
   device creation or storage is worse than a named failure: it moves the crash away
   from the first cause.
3. **`accept` stays the one deliberate loud failure** (`INVALID_SOCKET`,
   `WSAENETUNREACH`, caller named). It is bound and counted, not missing.
4. The count may stop above zero. Binding every name to a stub would make the
   scoreboard lie.

## Next on the scoreboard

The next surface with a real, self-contained implementation is `GameInputCreate`
(COM object graph over the translator's `gameinput.rs`). The renderer and audio
groups wait for N1/N3 by design.

## Reproduction

```text
$ cargo run --release -p riptide-loader --example run -- --exe <title exe> --cache <outside repo> --no-entry
mode: bind-only
first missing: d3d12_xs.dll!D3D12ConfigureVirtualMemoryX
bound: hle=13 host=477 title=72 missing=25
title xboxbvhbuilder.dll: hle=1 host=56 title=0 missing=0
title amd_fidelityfx_loader_xbox.dll: hle=0 host=22 title=0 missing=0
title libhttpclient.gdk.dll: hle=0 host=198 title=0 missing=0
title bink2scarlett.dll: hle=2 host=58 title=0 missing=0
```
