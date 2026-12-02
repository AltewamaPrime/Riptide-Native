# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader is built and not yet run.** `crates/riptide-loader` has the Windows path:
map the prepared image, map the four title DLLs as modules, bind 68 modules / 587
imports, run TLS callbacks, start entry. Ours surfaces bind to loud stubs; host
exports come from `LoadLibrary`/`GetProcAddress`; title exports from the mapped DLLs;
`accept` is a caller-naming stub. 11 loader tests pass; clippy clean.

The first live run is waiting for the maintainer's confirmation. The GPU is free, but
launching the title needs `tools/game.lock` and a confirmed quiet machine.

## One next action

When confirmed: take `tools/game.lock`, then run

```powershell
cargo run --release -p riptide-loader --example run -- `
  --exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  --cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-loader
```

Capture stderr and `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-loader\loader-report.txt`.
Then write `docs/evidence/2026-12-02/2026-12-02-loader-live-1.md` with the report and
the command. The report's first line is the first failure: module, import,
ordinal/name, address tried, provenance; an entry fault names RIP/module/RVA and the
last five imports bound.

## Acceptance

- The live report exists, with the parsed/bound/failed sections and the failure first.
- Every unresolved import, ordinal, missing DLL and fault is named; no "boot failed"
  summary without the line.
- The `accept` stub, if hit, names the caller's module+RVA.
- No game data enters the repository; the cache and log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Windows loader path | map/bind/TLS/entry, 11 loader tests, clippy clean, not yet run | `crates/riptide-loader/src/{win,tls,thunks,resolve,boot}.rs`; `examples/run.rs` |
| Binding plan | `Resolver`/`Resolution`/`BindReport`; first failure in image order; 2 tests | `crates/riptide-loader/src/plan.rs` |
| N0.2 `prepare()` | DLL true, entry 0, imports 0, TLS callback 0; 3 tests; BLAKE3 `b99f876b…` | `docs/evidence/2026-12-02/2026-12-02-loader-prepare.md` |

## Rules for this session

- **Ask before launching.** The machine is free, but take `tools/game.lock` and confirm
  nothing else is measuring. Do not launch for N2.
- **The first failure is the result.** If the first line is `accept`, that is a title
  result (name the caller), not a loader bug.
- **N2 is core and has no copy fallback.** The placement contract is known; the
  temporal ring question is parked until N4/N5 or a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
