# Live loader run 3: six runtime exports, resolved in one block

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-3`

## Result

The load of `xgameruntime.dll` now succeeds through the kernel-loader HLE. The title
immediately resolves six exports from the pseudo handle, each currently unimplemented,
in this order:

```text
MISSING-EXPORT xgameruntime.dll!QueryApiImpl from game_scarlett_master.exe+0x55e2ae7 -> null
MISSING-EXPORT xgameruntime.dll!InitializeApiImpl from game_scarlett_master.exe+0x55e2b0c -> null
MISSING-EXPORT xgameruntime.dll!InitializeApiImplEx from game_scarlett_master.exe+0x55e2b33 -> null
MISSING-EXPORT xgameruntime.dll!InitializeApiImplEx2 from game_scarlett_master.exe+0x55e2b5a -> null
MISSING-EXPORT xgameruntime.dll!XErrorReport from game_scarlett_master.exe+0x55e2b8b -> null
MISSING-EXPORT xgameruntime.dll!UninitializeApiImpl from game_scarlett_master.exe+0x55e2bc3 -> null
```

All six lines fall within the same 1-2 ms window (04:57:09.632-633) and adjacent caller
RVAs in one function (`0x55e2a70`, the title's runtime stub). This is **not a retry**:
the stub resolves the whole function table once, then fails because every pointer is
null.

No `MISSING-CALL` was printed. `D3D12ConfigureVirtualMemoryX` returned `S_OK` again.

## How it ended

Windows recorded the same assert as run 2:

```text
Faulting module: riptide-image-b99f876b74d4a77f.dll
Exception code: 0x80000003
Fault offset: 0x0000000005a91c21
```

The assert site is the same `game_scarlett_master.exe+0x5a91c21` shown in run 2: the
runtime initialisation helper returned a failure because the resolved table was null,
and the caller executed `int3`.

## Implemented after the run

`crates/riptide-loader/src/hle/xgameruntime.rs` now exports the six names with real
initialisation behaviour:

| export | behaviour |
|---|---|
| `InitializeApiImpl(version, build)` | logs, `S_OK` |
| `InitializeApiImplEx(version, build, flags)` | logs, `S_OK` |
| `InitializeApiImplEx2(version, build, flags, options)` | logs, `S_OK` |
| `UninitializeApiImpl()` | logs, returns |
| `XErrorReport(hr, message)` | logs HRESULT and message |
| `QueryApiImpl(provider, iid, out)` | clears `out`, logs `MISSING-QAPI provider=… iid=… from … -> NOT_SUPPORTED` once per pair, returns `HRESULT_FROM_WIN32(ERROR_NOT_SUPPORTED)` |

The initialisers are the translator's behaviour (`victory-hle/src/modules/xgameruntime.rs:193-214`).
`QueryApiImpl` is deliberately a named failure, not a fake object: the first area the
title asks for becomes the next implementable piece.

Six claims were added. Bind-only is unchanged at **21 HLE / 470 host / 72 title / 24
missing** because these are dynamic exports, not imports; the loader tests are now 30.

## Pattern recorded

`docs/decisions/0008-dynamic-console-dependencies.md` records the rule this run
proved: a static import census is a lower bound. Dynamic `LoadLibraryExW` and
`GetProcAddress` lookups are part of the ABI, and a report may not call the loader
complete because the import table is bound.

## Call order so far

| run | first event | caller | result |
|---:|---|---|---|
| 1 | `MISSING-CALL D3D12ConfigureVirtualMemoryX` | `+0x1e1cfe5` | `E_NOTIMPL`, assert at `+0x1e1cfe9` |
| 2 | `LoadLibraryExW(xgameruntime.dll)` | `+0x5a91bd0` path | null, assert at `+0x5a91c21` |
| 3 | six `MISSING-EXPORT` lookups | `+0x55e2ae7`…`+0x55e2bc3` | all null, same assert |

## Next

Run 4 should show the initialisers succeeding and, if the title calls into a runtime
area, a `MISSING-QAPI provider=… iid=…` line. That GUID pair is the next area to
implement. If the title proceeds without a query, say so: the initialisation surface
was the whole requirement at this point.
