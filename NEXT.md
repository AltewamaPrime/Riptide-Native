# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 is done: the title creates its own real device and queues.** Run 13
(`docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`) used the real path
(`RIPTIDE_D3D12_REAL=1`) and created a host `ID3D12Device` (12_0), answered
`GetCustomHeapProperties` for heap kinds 1/2/3, and created a real direct
`ID3D12CommandQueue`. Everything after the device/queues is the renderer.

Run 14 (`docs/evidence/2026-12-02/2026-12-02-loader-live-14.md`) added the fence and
console-queue slice: five shared host fences (`flags=0x1`) and four real host COMPUTE
queues from `CreateCommandQueueX` (console engines 1, 2, 3 and engine 0/queue 1). The
queue mapping is logged once per distinct console key.

Run 15 (`docs/evidence/2026-12-02/2026-12-02-loader-live-15.md`) added the real DIRECT
host allocator; the title then named `CreateCommandListX` (slot 73) with the same
allocator and the console description `{kind=0 DIRECT, flags=2, nodes=1,
barrier_batch=0}`.

The command-list slice is implemented: a real host graphics list from slot 73, Close at
9, Reset at 10 and 139, allocator/list kind pairing with both kinds and the caller RVA,
and stream counters (calls/lists/draws/dispatches/copies, first twenty calls of the
first list). The flags are decoded, not passed: `flags=0x2`/`0x6` are unrecovered
console-only hints, not the known `ENABLE_IB_CHAINING=0x1`.

Run 16 (`docs/evidence/2026-12-02/2026-12-02-loader-live-16.md`) accepted the slice:
581 lists created/closed, DIRECT and COMPUTE, with the kind pairing held. The first
list's calls were `SyncBottomOfPipeX` (131/132), `SyncTopOfPipeX`, `Close`; there was no
`Reset`. Stream counts: **lists=581, calls=591, draws=0, dispatches=0, copies=0** — no
recording call has arrived. The assert is frame pacing: `SetFrameIntervalX` (slot 78)
was handled, `ScheduleFrameEventX` (slot 79) failed at `+0x2478dee`.

Bind-only: **31 HLE / 463 host / 72 title / 21 missing**, 21 traps. Tests: 62.

## One next action

**Implement frame pacing (slots 78-81), then request run 17.** Per
`docs/plans/N3-entry.md`:

1. `SetFrameIntervalX` (slot 78): keep and log the console interval.
2. `ScheduleFrameEventX` (slot 79): accept the scheduled event; the title asserts on
   failure here.
3. `WaitFrameEventX` (slot 80): the frame boundary; increment the frame counter so
   `lists_per_frame` becomes real.
4. `GetFrameStatisticsX` (slot 81): zero statistics.

The first recording call remains the next unknown after pacing. The first texture,
buffer or swapchain still gets the N3 resource policy written before it is wrapped. Do
not launch run 17 until the pacing slice is testable; then request it with cache
`riptide-live-17` (and `-RealDevice`).

## Acceptance

- The first live failure is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (21 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 16 + command lists | 581 lists created/closed; first list SyncBottom/SyncTop/Close; 591 calls, 0 draws/dispatches/copies; next frame pacing | `docs/evidence/2026-12-02/2026-12-02-loader-live-16.md` |
| Run 16 attempt 1 | `LOCK HELD` (PID 22804, lift-capture); runner built; no title launched | `docs/evidence/2026-12-02/2026-12-02-loader-run16-blocked.md` |
| Command list + counters | real host graphics list from slot 73; Close/Reset 9/10/139; allocator/list kind check; flags decoded; stream counters | `crates/riptide-loader/src/hle/d3d12_xs.rs`; `docs/plans/N3-entry.md` |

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
