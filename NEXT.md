# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: three live runs, three named requirements, all fixed.** Run 1 named
`D3D12ConfigureVirtualMemoryX` (implemented). Run 2 found a dynamic dependency,
`LoadLibraryExW("xgameruntime.dll")`; the kernel-loader HLE now answers console loads
with stable pseudo handles. Run 3 resolved six runtime exports in one block
(`QueryApiImpl`, three `InitializeApiImpl*`, `XErrorReport`, `UninitializeApiImpl`);
all six are now implemented. `QueryApiImpl` returns `NOT_SUPPORTED` and logs
`MISSING-QAPI provider=<guid> iid=<guid> from <module>+0x<rva>` for the first area the
title asks for.

Bind-only: **21 HLE / 470 host / 72 title / 24 missing**, 24 traps, all title DLLs at 0.
Evidence: `docs/evidence/2026-12-02/2026-12-02-loader-live-3.md`. The pattern is ADR
0008: a static import census is a lower bound.

## One next action

**Do not launch a fourth instance on your own.** Run 4 is requested in
`docs/REQUESTS.md` (one instance, 120 s, lock-aware). If the coordinator approves it,
run that exact command, release the lock in `finally`, and write
`docs/evidence/2026-12-02/2026-12-02-loader-live-4.md` with the first failure line
first and the ordered `MISSING-CALL` / `MISSING-EXPORT` / `MISSING-QAPI` list.

If refused: do not launch. Do not guess a runtime area from a GUID table; the run is the
authority on which area is reached first. `D3D12XboxCreateDevice` is still renderer-bound
and has not been called.

## Acceptance

- The live report's first line is the first failure, with caller module+RVA.
- Traps, pseudo handles and missing-export/null returns stay instruments; none is
  counted as an implementation.
- The missing-import table moves only for real static implementations with claims.
  Dynamic exports and areas are named in the live reports.
- `GetModuleHandleW` for a console DLL returns the same non-image handle every call.
- No game data enters the repository; cache/log paths are outside it.
- ADR 0008 stays the rule: static imports are a subset of the GDK ABI.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 3 + six runtime exports | six `MISSING-EXPORT` lines in one block; initialisers now real; `QueryApiImpl` names the area | `docs/evidence/2026-12-02/2026-12-02-loader-live-3.md` |
| Live run 2 + kernel-loader HLE | dynamic `xgameruntime.dll` load now ours; 21 HLE / 470 host / 72 title / 24 missing | `docs/evidence/2026-12-02/2026-12-02-loader-live-2.md` |
| Live run 1 + virtual-memory config | one missing call, then assertion; surface implemented | `docs/evidence/2026-12-02/2026-12-02-loader-live-1.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Take the lock with `CreateNew`, launch, release
  it in `finally`. Do not queue the next run while the current one is unanswered.
- **A static import census is a lower bound (ADR 0008).** Dynamic loads and
  `GetProcAddress` are part of the ABI.
- **The first failure is the result.** If the first line is `accept`, that is a title
  result (name the caller), not a loader bug.
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
