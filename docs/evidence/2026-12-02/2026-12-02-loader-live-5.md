# Live loader run 5: first input method, then the storage factory

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-5`
- Runner: `sha256=1C735790555FE1755805A8CC1AD52DB193A0DE8DD1840F2309D2C9029D600BCC`
  (recorded by `tools/run-bounded.ps1`, equal to `runner-sha256.txt` and the report line)

## First failure

`XCRDAPI.dll!DStorageGetFactory` was called from
`game_scarlett_master.exe+0x1d8e4f5` and returned `E_NOTIMPL` with a null factory. The
title checked both:

```text
0x1d8e4f0: call 0x5f3ff80          ; DStorageGetFactory
0x1d8e4fc: test rcx, rcx           ; factory null?
0x1d8e4ff: je   0x1d8e505
0x1d8e501: test eax, eax           ; HRESULT?
0x1d8e503: je   0x1d8e50d
0x1d8e505: int3
```

Windows confirms `STATUS_BREAKPOINT` (`0x80000003`) at title RVA `0x1d8e505`. This is a
**new** assert address again: run 4 stopped at `+0x5925915`, run 5 at `+0x1d8e505`.
The instructions after a successful create call factory vtable `+0x40` with
`0x02000000`; the translator's table calls that slot `SetStagingBufferSize`.

## First input method

Before the storage call, the input object was used and the first method was named:

```text
MISSING-GAMEINPUT RegisterDeviceCallback from game_scarlett_master.exe+0x592586e -> failure
```

The title **tolerated** that failure and continued. `GameInputCreate` therefore passed
its create check; the next input work is only needed when a run shows a method whose
failure is fatal. That method is `RegisterDeviceCallback`, but it is not the blocker.

## Parsed, then bound

```text
runner sha256=1C735790555FE1755805A8CC1AD52DB193A0DE8DD1840F2309D2C9029D600BCC
mode: entry
parsed: base=0x7ff8c9ba0000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=22 host=470 title=72 missing=23
traps bound: 23
```

## Runtime areas still tolerated

The five `MISSING-QAPI` pairs from run 4 repeated in the same first-seen order (provider
`073b7dcb…`, `37e56907…`, `01acd177…`, `973a344e…`, `e349bd1a…`), all
`NOT_SUPPORTED`, all tolerated. They remain a map, not the blocker.

## Implemented after the run

`crates/riptide-loader/src/hle/dstorage.rs` now binds `DStorageGetFactory`:

- accepts the factory IID `{62959d11-d45f-4884-a0a3-f7862ea243ae}`, returns `S_OK` and a
  real static object with the 16-slot factory table;
- `QueryInterface` clears out, logs the IID and returns `E_NOINTERFACE`; `AddRef` 1,
  `Release` 0;
- `SetStagingBufferSize` stores the value and returns `S_OK` (configuration only, no
  I/O);
- `OpenFile`, `CreateStatusArray`, `CreateQueue` and every other slot log
  `MISSING-DSTORAGE <method> from <module>+0x<rva> -> failure` once and return
  `E_NOTIMPL`.

ADR 0010 records that this is a boot instrument, not the streaming layer. Bind-only
after the change:

```text
first missing: d3d12_xs.dll!D3D12XboxCreateDevice
bound: hle=23 host=470 title=72 missing=22
traps bound: 22
```

## Launch record

The first run-5 attempt did not launch: a leftover `game.lock` existed with no holder.
It is recorded in `2026-12-02-loader-run5-blocked.md`. The file cleared on its own; the
approved run was then executed through `tools/run-bounded.ps1`, which rebuilt the
runner, verified the hash before the lock and again before launch, and released the
lock in `finally`. The hash in the report matches the build.

## Call order so far

| run | first event | caller | result |
|---:|---|---|---|
| 1 | `MISSING-CALL D3D12ConfigureVirtualMemoryX` | `+0x1e1cfe5` | `E_NOTIMPL`, assert `+0x1e1cfe9` |
| 2 | `LoadLibraryExW(xgameruntime.dll)` | `+0x5a91bd0` path | null, assert `+0x5a91c21` |
| 3 | six `MISSING-EXPORT` lookups | `+0x55e2ae7`… | all null, same assert |
| 4 | six exports real; `GameInputCreate` | `+0x59258c8` | assert `+0x5925915` |
| 5 | first input method; `DStorageGetFactory` | `+0x592586e`; `+0x1d8e4f5` | input tolerated; storage assert `+0x1d8e505` |

## Next

Run 6 should get past factory creation and `SetStagingBufferSize`, then name the first
real storage method (likely `OpenFile` or `CreateQueue`) or hit another assert.
`MISSING-DSTORAGE` is the next instrument one level down.
