# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: six live runs; the storage factory is past and the assert is in graphics.**
Run 6 returned `S_OK` from `DStorageGetFactory`, accepted `SetStagingBufferSize`, named
**no** `MISSING-DSTORAGE` method, and asserted at title RVA `0x2237178` in a
graphics/feature dispatch path (`[rsi+0xc] != 0` check). ADR 0010's second branch holds:
the factory object alone was enough; storage stays deferred.

Bind-only: **23 HLE / 470 host / 72 title / 22 missing**, 22 traps, title DLLs 0.
Evidence: `docs/evidence/2026-12-02/2026-12-02-loader-live-6.md`.

## One next action

**Do not launch run 7 on your own.** Run 7 is requested in `docs/REQUESTS.md`. It uses
the new breakpoint-context VEH to log `BREAKPOINT rip`, `rsi`, and twelve caller frames
at `+0x2237178`, which the title's own handler currently hides. If approved, launch
**only** through `tools/run-bounded.ps1` with cache `riptide-live-7`, then write
`docs/evidence/2026-12-02/2026-12-02-loader-live-7.md`: first failure, then parsed, then
bound.

If refused: decode `0x22370c0` and the `[rsi+0xc]` field offline; do not guess a
renderer surface. No fabricated device, file or queue.

## Acceptance

- The live report is first failure, then parsed, then bound, with caller module+RVA.
- `BREAKPOINT` frames name the caller chain; the assert is not attributed to a guess.
- The runner hash in the evidence equals `runner-sha256.txt` and the report line.
- Missing count falls only for real implementations with claims (22 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 6 + breakpoint VEH | storage factory accepted; no storage method; assert moves to `+0x2237178`; VEH added | `docs/evidence/2026-12-02/2026-12-02-loader-live-6.md` |
| Live run 5 + storage factory | input create passed; first input method tolerated; storage fatal at `+0x1d8e505` | `docs/evidence/2026-12-02/2026-12-02-loader-live-5.md` |
| Canonical launcher + hash guard | rebuild → hash → lock → recheck → launch; blocked attempts recorded | `tools/run-bounded.ps1`; `2026-12-02-loader-run5-blocked.md`, `...run6-blocked.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Always launch through
  `tools/run-bounded.ps1`; it rebuilds and hashes first. Never launch a binary the
  build did not just produce. If the lock is free and the run is approved, launch
  promptly.
- **The lock file is the arbiter.** If an active run holds it, do not launch and do not
  remove it. A fresh lock is not stale.
- **A static import census is a lower bound (ADR 0008).**
- **Input and storage objects are instruments (ADRs 0009, 0010).** No fabricated input
  or I/O; each method is replaced when a run names it.
- **The first failure is the result.** A new assert address is progress; the VEH names
  the frames. Same address means check the table contents, not just the pointers.
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
