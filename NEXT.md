# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: the title's first two failures are understood and fixed.** Live run 1
named `D3D12ConfigureVirtualMemoryX` (implemented, real configuration, `S_OK`). Live
run 2 then asserted because `LoadLibraryExW("xgameruntime.dll")` failed: a **dynamic**
console dependency the import table cannot show. The loader now answers console DLL
loads with pseudo handles (`src/hle/kernel.rs`) and marks `xgameruntime.dll` as ours
with its exports still unimplemented; unresolved lookups log
`MISSING-EXPORT <dll>!<name> from <module>+0x<rva>` and return null.

Bind-only: **21 HLE / 470 host / 72 title / 24 missing**, 24 traps, all title DLLs at 0.
Evidence: `docs/evidence/2026-12-02/2026-12-02-loader-live-2.md`.

## One next action

**Do not launch a third instance on your own.** Run 3 is requested in
`docs/REQUESTS.md` (one instance, 120 s, lock-aware). If the coordinator approves it,
run that exact command, release the lock in `finally`, and write
`docs/evidence/2026-12-02/2026-12-02-loader-live-3.md` with the first failure line
first and the ordered `MISSING-CALL` / `MISSING-EXPORT` list.

If refused: do not launch. The first `xgameruntime.dll` export is unknown until the
run; do not guess the GDK runtime order. Renderer-bound `D3D12XboxCreateDevice` is
not a candidate for a stub.

## Acceptance

- The live report's first line is the first failure, with caller module+RVA.
- Traps stay instruments: `traps bound` equals the missing count and no trap is
  counted as implemented.
- Dynamic exports are logged by name; a null from `GetProcAddress` is not success.
- Missing count falls only by real implementations with a signature claim.
- No game data enters the repository; cache/log paths are outside it.
- `docs/evidence/2026-12-02/2026-12-02-missing-classification.md` stays current when a
  surface moves.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 2 + kernel-loader HLE | no missing call; `xgameruntime.dll` load now ours; 21 HLE / 470 host / 72 title / 24 missing | `docs/evidence/2026-12-02/2026-12-02-loader-live-2.md` |
| `D3D12ConfigureVirtualMemoryX` implemented | 25 -> 24 missing; 13 -> 14 HLE | `src/hle/d3d12_xs.rs`; `2026-12-02-missing-classification.md` |
| Live run 1 with traps | one missing call, then `STATUS_BREAKPOINT`; `accept` not called | `docs/evidence/2026-12-02/2026-12-02-loader-live-1.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Take the lock with `CreateNew`, launch, release
  it in `finally`. Do not queue the next run while the current one is unanswered.
- **Traps and missing-export logs are instruments, not implementations.** The report
  must say what is bound and what is only a trap.
- **The first failure is the result.** If the first line is `accept`, that is a title
  result (name the caller), not a loader bug.
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
