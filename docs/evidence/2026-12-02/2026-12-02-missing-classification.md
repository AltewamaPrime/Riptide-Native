# Missing-import classification after xmem

- Date: 2026-12-02
- Command: `cargo run --release -p riptide-loader --example run -- --exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe --cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind10 --no-entry`
- Mode: bind-only. No title entry point, no title TLS callback, no title code.
- Result: main **30 HLE / 463 host / 72 title / 22 missing**; all four title DLLs at
  **0 missing**; **22 traps bound**. The first missing is
  `d3d12_xs.dll!D3D12XboxCreateDevice`.
- Baseline before `xmem`: `2026-12-02-loader-bind-only.md` (1 HLE / 476 host / 72 title
  / 38 missing).

The scoreboard is imports bound to a real implementation, not imports silenced. None of
the 22 below is a stub. Each has a working reference in the translator, and each is
deferred for a named reason. `accept` remains the only deliberate failure in the whole
image (loud stub, ADR 0006) and it is bound, not missing.

## Live runs 1-5 changed the picture five times

The first live trap run (`2026-12-02-loader-live-1.md`) called exactly one missing
import: `d3d12_xs.dll!D3D12ConfigureVirtualMemoryX` from
`game_scarlett_master.exe+0x1e1cfe5`. It returned `E_NOTIMPL`, and the title asserted
at `+0x1e1cfe9` (`STATUS_BREAKPOINT`). So that surface was implemented, not stubbed:

- `crates/riptide-loader/src/hle/d3d12_xs.rs`: validates the configuration, fills
  `lowest`/`highest` from `GetSystemInfo`, returns `S_OK`; no device.
- Claim: `D3D12ConfigureVirtualMemoryX`, arity 1.
- Missing went 25 -> 24; HLE went 13 -> 14.

The live run confirmed the table's order: the first call was the first missing name,
and the `d3d12_xs` group was already marked on the boot path at N1.

Live run 2 (`2026-12-02-loader-live-2.md`) then called no missing import at all.
`D3D12ConfigureVirtualMemoryX` returned `S_OK`, and the title asserted at
`game_scarlett_master.exe+0x5a91c21` because `LoadLibraryExW("xgameruntime.dll")`
returned null. That is a dynamic dependency the static import table cannot show. The
loader now answers it:

- `src/hle/kernel.rs`: pseudo handles for console DLL names, HLE-aware
  `GetProcAddress`, `GetModuleHandle`, `FreeLibrary`.
- `src/hle/xgameruntime.rs`: marks the DLL as ours; its exports are not implemented
  yet, so `GetProcAddress` logs `MISSING-EXPORT xgameruntime.dll!<name> from
  <module>+0x<rva>` once and returns null.
- HLE went 14 -> 21, host 477 -> 470; missing stayed 24 because no static import moved.

Live run 3 (`2026-12-02-loader-live-3.md`) then resolved six runtime exports in one
block: `QueryApiImpl`, `InitializeApiImpl`, `InitializeApiImplEx`,
`InitializeApiImplEx2`, `XErrorReport`, `UninitializeApiImpl`. All six were null, so the
same assert fired. That is one lookup block, not a retry. The six exports are now real
(three initialisers return `S_OK`, `UninitializeApiImpl` is a no-op, `XErrorReport`
logs). `QueryApiImpl` has no areas yet; it returns `NOT_SUPPORTED` and logs the first
provider/interface pair as `MISSING-QAPI … from …`, so run 4 names the next area. The
static missing count is still 24: these are dynamic exports, not imports.

Live run 4 (`2026-12-02-loader-live-4.md`) showed the six exports working:
`InitializeApiImplEx2` ran with the title's version/build/flags, the title asked for
five runtime areas (all logged in first-seen order), and then called
`GameInputCreate` from `game_scarlett_master.exe+0x59258c8`. The trap returned
`E_NOTIMPL` and the title asserted at `+0x5925915`, a **new** assert address. That is
the condition ADR 0006 set for implementing input: it is on the boot path.
`GameInput.dll #1` is now HLE (`src/hle/gameinput.rs`): a real COM object with working
`QueryInterface`/`AddRef`/`Release`/timestamp and named failures for every input
method (ADR 0009). Missing went 24 -> 23; HLE went 21 -> 22.

Live run 5 (`2026-12-02-loader-live-5.md`) used the input object: the first input method
was `RegisterDeviceCallback` from `+0x592586e`; its failure was tolerated. The title then
called `DStorageGetFactory` from `+0x1d8e4f5`; the trap returned `E_NOTIMPL` and a null
factory, and the title asserted at `+0x1d8e505`, another **new** address. The factory is
now HLE (`src/hle/dstorage.rs`): a real COM object with the 16-slot table, working
`IUnknown` and `SetStagingBufferSize`, and named `MISSING-DSTORAGE` failures for every
file/queue/status method (ADR 0010). Missing went 23 -> 22; HLE went 22 -> 23.

## Bound this pass

| imports | route | evidence |
|---|---|---|
| 12 main `xmem.dll` names + 1 in `XboxBvhBuilder` + 2 in `Bink2Scarlett` | HLE over `riptide_mem` | `crates/riptide-loader/src/hle/xmem.rs`; claims in `src/bind.rs` |
| `d3d12_xs.dll!D3D12SerializeVersionedRootSignature` (main and `XboxBvhBuilder`) | checked host alias to `d3d12.dll` | `HOST_ALIASES` in `src/boot.rs`; claim in `src/bind.rs` |
| `d3d12_xs.dll!D3D12ConfigureVirtualMemoryX` | HLE, real configuration | `src/hle/d3d12_xs.rs`; live run 1 |
| `LoadLibraryExW/A`, `LoadLibraryW/A`, `GetProcAddress`, `GetModuleHandleW/A`, `FreeLibrary` | HLE loader routing; console names become pseudo handles | `src/hle/kernel.rs`; live run 2 |
| `xgameruntime.dll` dynamic load | HLE pseudo module; six initialisation exports are real; other areas fail by name via `QueryApiImpl` | `src/hle/xgameruntime.rs`; live runs 2-3 |
| `GameInput.dll #1` (`GameInputCreate`) | HLE: real COM object, working `IUnknown` and timestamp, named failures for every input method (ADR 0009) | `src/hle/gameinput.rs`; live run 4 |
| `XCRDAPI.dll!DStorageGetFactory` | HLE: real COM factory, working `IUnknown` and `SetStagingBufferSize`, named failures for I/O methods (ADR 0010) | `src/hle/dstorage.rs`; live run 5 |
| `CreateFileW`, `GetFileAttributesW/ExW`, `FindFirstFileW`, `CreateDirectoryW`, `DeleteFileW`, `MoveFileExW` | HLE path logging, forwarded to host; `TITLE-PATH` with caller | `src/hle/files.rs`; bind-only 30 HLE |

`D3D12SerializeVersionedRootSignature` is a pure serializer: it takes the versioned
root-signature description and returns two `ID3DBlob`s. It creates no device, owns no
console handle, and the PC export is the same documented function. It is routed as
`Host`, not HLE, and carries a signature claim. If the first live run disagrees, the
fault names it and it moves to an owned implementation.

## Remaining 22: all implementable, none a stub

| DLL | symbols | count | reference | owner / why deferred |
|---|---|---:|---|---|
| `AcpHal.dll` | `AcpHalCreate`, `AcpHalAllocateShapeContexts`, `AcpHalReleaseShapeContexts`, `ApuAlloc`, `ApuCreateHeap`, `ApuFree`, `ApuIsVirtualAddressValid`, `ApuMapApuAddress`, `ApuMapVirtualAddress` | 9 | `victory-hle/src/modules/audio.rs` | N1 audio. Needs the shape/heap model; a fake success would mislead the title's audio init. |
| `chad.dll` | `XDspActivate`, `XDspDeactivate`, `XDspConnectWithMaximumStreamLimit`, `XDspDisconnect`, `XDspSubmitCommand` | 5 | `victory-hle/src/modules/dsp.rs` | N1 audio DSP. Command submission needs a real queue/consumer. |
| `xapu.dll` | `XApuConnect`, `XApuDisconnect`, `XApuEnqueueCommand`, `XApuDequeueResult`, `XApuGetResultCount` | 5 | `victory-hle/src/modules/apu.rs` | N1 audio. Same queue/consumer dependency as `chad`. |
| `d3d12_xs.dll` | `D3D12XboxCreateDevice` | 1 | `victory-hle/src/modules/d3d12x.rs` (`device::create`) | N1/N3 renderer. It creates the device; there is nothing honest to return before the renderer exists. |
| `xg_xs.dll` | `XGCreateTextureComputer`, `XGSuggestSwizzleMode` | 2 | `victory-hle/src/modules/xg.rs` | N1/N3 resource model. Swizzle advice is only meaningful with the texture layout it describes. |

Totals: 9 + 5 + 5 + 1 + 2 = 22.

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

The live runs are the authority on call order, not this table. Run 5 named the first
input method (`RegisterDeviceCallback`, tolerated) and the fatal storage surface
(`DStorageGetFactory`, now HLE). Run 6 should get past factory creation and
`SetStagingBufferSize`, then name the first real storage method through
`MISSING-DSTORAGE`. That method is the next piece. The five `MISSING-QAPI` pairs from
run 4 are recorded in first-seen order; they are the map for the runtime-area layer and
were tolerated at boot, so they are not the immediate blocker.

The first statically missing name is `D3D12XboxCreateDevice`, but it is renderer-bound
and has not been called. Audio and storage remain deferred until a run names them.

## Reproduction

```text
$ cargo run --release -p riptide-loader --example run -- --exe <title exe> --cache <outside repo> --no-entry
mode: bind-only
first missing: d3d12_xs.dll!D3D12ConfigureVirtualMemoryX
bound: hle=30 host=463 title=72 missing=22
title xboxbvhbuilder.dll: hle=1 host=56 title=0 missing=0
title amd_fidelityfx_loader_xbox.dll: hle=0 host=22 title=0 missing=0
title libhttpclient.gdk.dll: hle=0 host=198 title=0 missing=0
title bink2scarlett.dll: hle=2 host=58 title=0 missing=0
```
