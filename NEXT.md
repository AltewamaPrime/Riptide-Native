# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 is done: the title creates its own real device and queue.** Run 13
(`docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`) used the real path
(`RIPTIDE_D3D12_REAL=1`) and created a host `ID3D12Device` (12_0), answered
`GetCustomHeapProperties` for heap kinds 1/2/3, and created a real direct
`ID3D12CommandQueue` (`kind=0`). The title then asked for two more device objects:

- `CreateFence` (slot 36, `[rax+0x120]`, caller `+0x1d0b300`);
- `CreateCommandQueueX` (slot 48, `[rax+0x180]`, caller `+0x2478819`, console desc
  `{kind=2, flags=0, engine=1, queue=0}`).

Both returned `E_NOTIMPL`; the assert is now `+0x2478826` (`rsi=0x80004001`), the
slot-48 failure. Everything after the device/queue is the renderer.

Bind-only: **31 HLE / 463 host / 72 title / 21 missing**, 21 traps. Tests: 52.

## One next action

**Implement the two named device objects, then request run 14.** Per
`docs/plans/N3-entry.md`:

1. `CreateFence` (slot 36): a real host `ID3D12Fence` behind a console-headed fence
   object; real `IUnknown`, completed value, event/CPU wait and CPU signal.
2. `CreateCommandQueueX` (slot 48): map the console descriptor
   (`kind/flags/engine_or_pipe/queue`) to a real host queue, same object shape as
   slot 8.

No resource, heap, descriptor or swapchain until the title names one. Do not launch
run 14 until that slice is testable; then request it with cache `riptide-live-14`
(and `-RealDevice`).

## Acceptance

- The first live failure is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (21 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 13 + real device/queue | real host device; heap kinds 1/2/3 answered; direct queue accepted; next `CreateFence` + `CreateCommandQueueX`; assert `+0x2478826` | `docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`; ADR 0013 |
| Live run 12 + N3 entry | device created; `GetCustomHeapProperties` then `CreateCommandQueue` named; same assert; N3 entry written | `docs/evidence/2026-12-02/2026-12-02-loader-live-12.md`; `docs/plans/N3-entry.md` |
| Live run 11 + device boot instrument | OpenFile opened all RPFs; device named; 31 HLE / 21 missing | `docs/evidence/2026-12-02/2026-12-02-loader-live-11.md`; ADR 0012 |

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
- **The device is real behind `RIPTIDE_D3D12_REAL=1`; the instrument stays for
  comparison (ADR 0013).**
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
