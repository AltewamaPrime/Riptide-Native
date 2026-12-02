# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: four live runs, each one layer deeper.** Run 4 showed the six runtime
exports working (`InitializeApiImplEx2` ran), five runtime areas named by GUID (all
`NOT_SUPPORTED`, tolerated), and then `GameInputCreate` called from
`game_scarlett_master.exe+0x59258c8`. Its failure produced a **new** assert at
`+0x5925915`. Input is on the boot path, so `GameInput.dll #1` is now HLE: a real COM
object with working `IUnknown`/timestamp and named failures for every input method
(ADR 0009).

Bind-only: **22 HLE / 470 host / 72 title / 23 missing**, 23 traps, all title DLLs at 0.
Evidence: `docs/evidence/2026-12-02/2026-12-02-loader-live-4.md`. ADR 0008: a static
census is a lower bound; ADR 0009: the input object is a boot instrument.

## One next action

**Do not launch a fifth instance on your own.** Run 5 is requested in
`docs/REQUESTS.md` (one instance, 120 s, lock-aware, **rebuild first**). If approved,
run that exact command, release the lock in `finally`, and write
`docs/evidence/2026-12-02/2026-12-02-loader-live-5.md` with the first failure line
first, then parsed, then bound.

If refused: do not launch. Do not guess input method order; the run names it. Do not
fabricate readings or devices to move the assert.

## Acceptance

- The live report is first failure, then parsed, then bound, with caller module+RVA.
- `MISSING-GAMEINPUT` names the first input method; it is not counted as implemented.
- The five `MISSING-QAPI` pairs stay in first-seen order and are not treated as the
  blocking layer until a run shows they are.
- Missing count falls only for real implementations with claims (23 now).
- No game data enters the repository; cache/log paths are outside it.
- Rebuild the release runner before every launch; a stale binary is not a run.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 4 + input object | runtime exports work; five area GUIDs; GameInputCreate called; assert moves to `+0x5925915`; 24 -> 23 missing | `docs/evidence/2026-12-02/2026-12-02-loader-live-4.md` |
| Live run 3 + six runtime exports | six `MISSING-EXPORT` lookups in one block, then same assert; exports implemented | `docs/evidence/2026-12-02/2026-12-02-loader-live-3.md` |
| Live run 2 + kernel-loader HLE | dynamic `xgameruntime.dll` load answered; pseudo handles | `docs/evidence/2026-12-02/2026-12-02-loader-live-2.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Rebuild, take the lock with `CreateNew`,
  launch, release it in `finally`. Do not queue the next run while the current one is
  unanswered.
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
