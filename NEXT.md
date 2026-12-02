# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: four live runs done; run 5 is blocked by a leftover lock file.** Run 4 got
past the six runtime exports and five area queries, then called `GameInputCreate` and
asserted at `+0x5925915`. The input object now exists (ADR 0009): real `IUnknown` and
timestamp, named `MISSING-GAMEINPUT` failures for every input method. Bind-only is
**22 HLE / 470 host / 72 title / 23 missing**, 23 traps, title DLLs 0.

Run 5 did **not** launch. `tools/run-bounded.ps1` rebuilt and hashed the runner, then
stopped at `LOCK HELD`. The lock file exists but no process holds it (exclusive open
succeeds; empty file created 06:02:13; no game/runner process). It is under the
45-minute stale threshold, so it was not removed. Evidence:
`docs/evidence/2026-12-02/2026-12-02-loader-run5-blocked.md`.

## One next action

**The coordinator clears the leftover `game.lock` (or confirms it stale).** Then run
the exact canonical command in `docs/REQUESTS.md` with cache `riptide-live-5`. Do not
delete another tool's lock file unilaterally, and do not launch while the file exists.

`tools/run-bounded.ps1` always rebuilds, hashes, refuses a mismatch before the lock and
again before launch, records the hash in `loader-report.txt`, and releases the lock in
`finally`. Use it for every run; the inline command is gone.

If the lock stays, continue offline: no input method order is guessed, and no input is
fabricated.

## Acceptance

- The live report is first failure, then parsed, then bound, with caller module+RVA.
- `MISSING-GAMEINPUT` names the first input method; it is not counted as implemented.
- The runner hash in the evidence equals the hash in `loader-report.txt` and
  `runner-sha256.txt`.
- Missing count falls only for real implementations with claims (23 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Canonical launcher + hash guard | build → hash → lock → recheck → launch; run 5 blocked, not launched | `tools/run-bounded.ps1`; `2026-12-02-loader-run5-blocked.md` |
| Live run 4 + input object | runtime works; five area GUIDs; input call; assert moves to `+0x5925915`; 24 -> 23 missing | `docs/evidence/2026-12-02/2026-12-02-loader-live-4.md` |
| Live run 3 + six runtime exports | six lookups in one block; exports implemented | `docs/evidence/2026-12-02/2026-12-02-loader-live-3.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Always launch through
  `tools/run-bounded.ps1`; it rebuilds and hashes first. Never launch a binary the
  build did not just produce.
- **The lock file is the arbiter.** If it exists and cannot be created new, do not
  launch. Under 45 minutes it is not stale; ask the coordinator to clear it.
- **A static import census is a lower bound (ADR 0008).**
- **The input object is an instrument (ADR 0009).** No fabricated input; each method is
  replaced when a run names it.
- **The first failure is the result.** A new assert address is progress; same address
  means check the table contents, not just the pointers.
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
