# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: five live runs; input and storage creation are past.** Run 5 passed
`GameInputCreate`, named the first input method (`RegisterDeviceCallback`, tolerated),
then asserted at `+0x1d8e505` because `DStorageGetFactory` failed. The storage factory
is now HLE (ADR 0010): real COM factory, working `IUnknown` and
`SetStagingBufferSize`, named `MISSING-DSTORAGE` failures for every I/O method.

Bind-only: **23 HLE / 470 host / 72 title / 22 missing**, 22 traps, all title DLLs at 0.
Runner hash for the last run:
`1C735790555FE1755805A8CC1AD52DB193A0DE8DD1840F2309D2C9029D600BCC`. Evidence:
`docs/evidence/2026-12-02/2026-12-02-loader-live-5.md`.

## One next action

**Run 6 did not launch: the lock is held by an active title run**
(`victory-rtcache.exe run <title> --console series-x --execute`, PID 1556). It is fresh,
not stale; do not remove it. Evidence:
`docs/evidence/2026-12-02/2026-12-02-loader-run6-blocked.md`.

When the lock clears, run the exact canonical command in `docs/REQUESTS.md` with cache
`riptide-live-6` (or `riptide-live-6b` if the cache exists). It rebuilds and hashes
first, refuses a mismatch before the lock and again before launch, records the hash, and
releases the lock in `finally`. Then write
`docs/evidence/2026-12-02/2026-12-02-loader-live-6.md`: first failure, then parsed, then
bound.

If refused or still blocked: do not launch. Do not guess the storage method order; the
run names it. Do not fabricate a file, queue, status array or completion.

## Acceptance

- The live report is first failure, then parsed, then bound, with caller module+RVA.
- `MISSING-DSTORAGE` names the first storage method; it is not counted as implemented.
- The runner hash in the evidence equals `runner-sha256.txt` and the report line.
- Missing count falls only for real implementations with claims (22 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 5 + storage factory | input create passed; first input method tolerated; DStorage fatal at `+0x1d8e505`; 23 -> 22 missing | `docs/evidence/2026-12-02/2026-12-02-loader-live-5.md` |
| Canonical launcher + hash guard | rebuild → hash → lock → recheck → launch; blocked attempt recorded | `tools/run-bounded.ps1`; `2026-12-02-loader-run5-blocked.md` |
| Live run 4 + input object | runtime works; five area GUIDs; input call; assert moved to `+0x5925915` | `docs/evidence/2026-12-02/2026-12-02-loader-live-4.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Always launch through
  `tools/run-bounded.ps1`; it rebuilds and hashes first. Never launch a binary the
  build did not just produce.
- **The lock file is the arbiter.** If it exists and cannot be created new, do not
  launch. Under 45 minutes it is not stale; ask the coordinator to clear it.
- **A static import census is a lower bound (ADR 0008).**
- **Input and storage objects are instruments (ADRs 0009, 0010).** No fabricated input
  or I/O; each method is replaced when a run names it.
- **The first failure is the result.** A new assert address is progress; same address
  means check the table contents, not just the pointers.
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
