# Live loader run 4: runtime initialises, five area queries, then GameInputCreate

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-4b`

## First failure

`GameInputCreate` (`GameInput.dll #1`) was called from
`game_scarlett_master.exe+0x59258c8` and returned `E_NOTIMPL`. The title checked the
HRESULT at `+0x59258c8` and executed `int3` at `+0x5925915`:

```text
0x59258c3: call 0x5f3fed0          ; GameInputCreate
0x59258c8: test eax, eax
0x59258ca: js   0x5925915          ; int3 on failure
...
0x5925915: int3
```

Windows confirms `STATUS_BREAKPOINT` (`0x80000003`) at title RVA `0x5925915`. This is a
**new** assert address; run 3 stopped at `+0x5a91c21`. The runtime initialisation
layer is behind us.

## Parsed, then bound

```text
mode: entry
parsed: base=0x7ff88fe50000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=21 host=470 title=72 missing=24
traps bound: 24
title xboxbvhbuilder.dll: hle=1 host=56 title=0 missing=0
title amd_fidelityfx_loader_xbox.dll: hle=3 host=19 title=0 missing=0
title libhttpclient.gdk.dll: hle=6 host=192 title=0 missing=0
title bink2scarlett.dll: hle=2 host=58 title=0 missing=0
```

## What succeeded before the failure

`D3D12ConfigureVirtualMemoryX` returned `S_OK`. The six `xgameruntime.dll` exports
exist, and the title called `InitializeApiImplEx2`:

```text
InitializeApiImplEx2 version=109083579393810 build=112098646433501 flags=2 options=0x0
```

It then asked for five runtime areas through `QueryApiImpl`, each from
`game_scarlett_master.exe+0x55de08c`, in this first-seen order:

| # | provider | iid | result |
|---:|---|---|---|
| 1 | `073b7dcb-1fcf-4030-94be-e3c9eb623428` | `073b7dcb-1fcf-4030-94be-e3c9eb623428` | `NOT_SUPPORTED` |
| 2 | `37e56907-2f10-41e8-b72f-36edb185331a` | `bf2346b2-39af-4658-b5ea-44713c7e83b3` | `NOT_SUPPORTED` |
| 3 | `01acd177-91f9-4763-a38e-ccbb55ce32e0` | `01acd177-91f9-4763-a38e-ccbb55ce32e0` | `NOT_SUPPORTED` |
| 4 | `973a344e-24bf-4d0f-8457-56c534892b29` | `2549f142-6419-4a06-97b5-931aab7c2f34` | `NOT_SUPPORTED` |
| 5 | `e349bd1a-fc20-4e40-b99c-4178cc6b409f` | `1861cf2e-e18b-4834-a9f5-b4a4e6efb4cf` | `NOT_SUPPORTED` |

The title tolerated all five failures and continued to input. That table is the
first-seen order for the next runtime area layer; the GUIDs are not named in the
image, so they stay identifiers until a run shows which one matters.

## `GameInputCreate` is on the boot path

ADR 0006 said to implement `GameInput.dll #1` if the title calls it before the world.
It does. `crates/riptide-loader/src/hle/gameinput.rs` now returns `S_OK` and a real
static COM object with the console's 22-slot table:

- `QueryInterface` clears its out pointer and returns `E_NOINTERFACE`, logging the IID;
- `AddRef` returns 1, `Release` returns 0;
- the timestamp returns monotonic microseconds;
- every reading, registration, device, dispatcher, aggregate, OEM and focus method logs
  `MISSING-GAMEINPUT <method> from <module>+0x<rva> -> failure` once and returns
  `E_NOTIMPL` or zero.

No input is fabricated. ADR 0009 records that this object is a boot instrument, not the
input layer, and is replaced method by method.

`GameInput.dll #1` moves from missing to HLE. Bind-only after the change:

```text
first missing: d3d12_xs.dll!D3D12XboxCreateDevice
bound: hle=22 host=470 title=72 missing=23
traps bound: 23
```

## Attempt 1 was a false start

The first launch used a `run.exe` built before the six runtime exports were added. It
reproduced run 3's six `MISSING-EXPORT` lines and the old `+0x5a91c21` assert. That
launch is **not** evidence about the six exports. The release runner was rebuilt
(`target/release/examples/run.exe`, 06:01:21) and the approved run was repeated once
with the corrected binary; all results above are from that second launch. The lock was
taken with `CreateNew` and released in `finally` in both cases.

## Call order so far

| run | first event | caller | result |
|---:|---|---|---|
| 1 | `MISSING-CALL D3D12ConfigureVirtualMemoryX` | `+0x1e1cfe5` | `E_NOTIMPL`, assert at `+0x1e1cfe9` |
| 2 | `LoadLibraryExW(xgameruntime.dll)` | `+0x5a91bd0` path | null, assert at `+0x5a91c21` |
| 3 | six `MISSING-EXPORT` lookups | `+0x55e2ae7`…`+0x55e2bc3` | all null, same assert |
| 4 | six exports real; `GameInputCreate` | `+0x59258c8` | five areas named, then assert at `+0x5925915` |

## Next

Run 5 should name the first `IGameInput` method the title calls, through
`MISSING-GAMEINPUT`. That method is the next piece. If it instead fails inside the
object's refcount or interface handling, that is a bug in the instrument and the assert
address will say so.
