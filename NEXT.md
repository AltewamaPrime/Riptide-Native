# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader + N1 `xmem`: entry ran once, and the first named surface is fixed.** All
25 missing imports were bound to report traps (first call logs
`MISSING-CALL <dll>!<symbol> from <module>+0x<rva>`, then returns the symbol's failure
shape; never counted as implemented). Live run 1 called exactly one:
`d3d12_xs.dll!D3D12ConfigureVirtualMemoryX` from
`game_scarlett_master.exe+0x1e1cfe5`; it returned `E_NOTIMPL` and the title raised
`STATUS_BREAKPOINT` at `+0x1e1cfe9`. Evidence:
`docs/evidence/2026-12-02/2026-12-02-loader-live-1.md`.

That surface is now implemented (`src/hle/d3d12_xs.rs`: validate, fill host user-space
range, `S_OK`). Bind-only is **14 HLE / 477 host / 72 title / 24 missing**; all title
DLLs at 0 missing; `traps bound: 24`. First missing is
`d3d12_xs.dll!D3D12XboxCreateDevice` (renderer-bound, may not be the next call).

## One next action

**Do not launch a second instance on your own.** Run 2 is requested in
`docs/REQUESTS.md` (one instance, 120 s, lock-aware). If the coordinator approves it,
run that exact command, release the lock in `finally`, and write
`docs/evidence/2026-12-02/2026-12-02-loader-live-2.md` with the first failure line
first and the ordered `MISSING-CALL` list.

If refused: do not launch. The next implementable item in call order is unknown until
run 2. `GameInputCreate` is only next if the run shows input is reached before the
world; `D3D12XboxCreateDevice` needs the renderer and is not a candidate for a stub.

## Acceptance

- The live report's first line is the first failure, with caller module+RVA.
- Traps stay instruments: `traps bound` equals the missing count and no trap is
  counted as implemented.
- Missing count falls only by real implementations with a signature claim.
- No game data enters the repository; cache/log paths are outside it.
- `docs/evidence/2026-12-02/2026-12-02-missing-classification.md` stays current when a
  surface moves (25 -> 24 already recorded).

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 1 with traps | one missing call (`D3D12ConfigureVirtualMemoryX`), then `STATUS_BREAKPOINT`; `accept` not called | `docs/evidence/2026-12-02/2026-12-02-loader-live-1.md` |
| `D3D12ConfigureVirtualMemoryX` implemented | 25 -> 24 missing; 13 -> 14 HLE; first missing now `D3D12XboxCreateDevice` | `src/hle/d3d12_xs.rs`; `2026-12-02-missing-classification.md` |
| `xmem` over `riptide_mem` + serializer alias | 38 -> 25 missing; title DLLs all 0 | `docs/evidence/2026-12-02/2026-12-02-missing-classification.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Take the lock with `CreateNew`, launch, release
  it in `finally`. Do not queue the next run while the current one is unanswered.
- **Traps are instruments, not implementations.** The report must say how many are
  bound; the missing count does not fall when a trap answers.
- **The first failure is the result.** If the first line is `accept`, that is a title
  result (name the caller), not a loader bug.
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
