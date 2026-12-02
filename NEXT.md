# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: seven live runs. The assert at `+0x2237178` is a title lookup miss, not an
HLE object.** Run 7's VEH found `rsi=0xd01539b00` in **private/heap**, `[rsi]=0`,
`+0xc=0`; the creation site is title code at `0x2236d85` (a zeroed 0x28-byte
allocation). It is passed to `0x2236e00`, whose lookup at `0x56eb10` fails, leaving the
output field zero and reaching `int3`. No GameInput/DStorage/QAPI object is involved.

Bind-only: **23 HLE / 470 host / 72 title / 22 missing**, 22 traps, title DLLs 0.
Evidence: `docs/evidence/2026-12-02/2026-12-02-loader-live-7.md`.

## One next action

**Start the N3 entry, not another loader wrapper.** Run 12 named
`GetCustomHeapProperties` (slot 26) then `CreateCommandQueue` (slot 8); the design is
`docs/plans/N3-entry.md`. Implement, in order:

1. a real host `ID3D12Device` replacing the ADR 0012 boot table;
2. real `GetCustomHeapProperties`;
3. a real `CreateCommandQueue`;
4. the first real resource method the title names.

No placeholder resources, no fabricated completion, no frame claims. No run 13 until
that slice is testable; then request it through `tools/run-bounded.ps1` (cache
`riptide-live-13`).

## Acceptance

- The lookup key/table is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (22 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 12 + N3 entry | device created; `GetCustomHeapProperties` then `CreateCommandQueue` named; same assert; N3 entry written | `docs/evidence/2026-12-02/2026-12-02-loader-live-12.md`; `docs/plans/N3-entry.md` |
| Live run 11 + device boot instrument | OpenFile opened all RPFs; device named; 31 HLE / 21 missing | `docs/evidence/2026-12-02/2026-12-02-loader-live-11.md`; ADR 0012 |
| Live run 10 + OpenFile | `G:\appdata0.rpf` resolves; OpenFile was the blocker; now real | `docs/evidence/2026-12-02/2026-12-02-loader-live-10.md`; ADR 0010 |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Launch only through
  `tools/run-bounded.ps1` (rebuild, hash, lock, recheck, launch). If the lock is free
  and the run is approved, launch promptly; if an active run holds it, wait or stop.
- **A breakpoint VEH logs and passes the exception on.** Never swallow it or continue
  past an assert.
- **Never fabricate a field to pass a check.** `[rsi+0xc]` is a symptom; find its
  producer.
- **A static import census is a lower bound (ADR 0008).**
- **Input and storage objects are instruments (ADRs 0009, 0010).**
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
