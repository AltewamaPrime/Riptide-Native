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
recording call has arrived.

Run 17 (`docs/evidence/2026-12-02/2026-12-02-loader-live-17.md`) accepted frame pacing
(ADR 0014): a 33,333 us interval, origin and flip scheduled at offset 0. The title did
not wait; the next call is `GetDescriptorHandleIncrementSize` (slot 15, heap type 0).

Run 18 (`docs/evidence/2026-12-02/2026-12-02-loader-live-18.md`) accepted the host
increment size (32 for CBV/SRV/UAV), then named the first GPU-memory resource:
`CreatePlacedResourceX` (device slot 133) at a title VA, state UNDEFINED, before any
descriptor heap. The resource policy is written before wrapping it:
`docs/plans/N3-resource-policy.md` and ADR 0015.

Run 19 (`docs/evidence/2026-12-02/2026-12-02-loader-live-19.md`) ran the slot-133 slice.
The first resource is a **174 MiB write-heavy buffer** at VA `0x162f0000`
(`flags=0x20004`, UAV, format 0, layout 1). The classifier returned `WriteHeavy` and the
named `RESOURCE-PLACEMENT` failure; no host resource or copy was created, and the title
asserted at `+0x19f4f58`.

The buffer is the translator's 174 MB constants/skinning span: the size is exactly
`0xAE00000`, and the call returns inside the routine `port.rs:4-5` identifies at
`+0x1e86440`. The `copied from 0x...+0xae00000` traffic line is an **upload source**
(`copystat.rs:186-188`, `:1423-1435`), not a readback; the title writes 17 MB a frame in
~600 pieces (`port.rs:20-21`). CPU reads of GPU-written bytes are unproven: the
translator's copy-back is defensive because it has no read hook
(`riptide-journal.md:222-240`).

Bind-only: **31 HLE / 463 host / 72 title / 21 missing**, 21 traps. Tests: 72.

## One next action

**Review and approve ADR 0016 (`docs/decisions/0016-write-heavy-backing.md`), then
implement slice 1 and request run 20.**

ADR 0016 backs write-heavy resources with a real GPU-local resource and watches CPU
access, so uploads and copy-backs are counted and demand-driven; it does not copy back
blindly. In-place placement stays rejected by measurement (`riptide-journal.md:355-372`:
fps 18.9 -> 7.6), and `GPU_UPLOAD` cannot alias the title VA.

Slice 1 (run 20):

1. Create the real GPU-local committed resource for the write-heavy class (buffer,
   174 MiB) and return it with the console description and host GPU address.
2. Install the page watch over the title range and log/count read and write faults and
   dirty pages. No upload or readback yet: `ExecuteCommandLists` is not reached, so no
   GPU work consumes the data.
3. Read the stream counters and the next call before forwarding it.

Run 20 measures the real access pattern and the next call; it makes no frame claim.
Upload/readback are slice 2, after execution exists.

Check the lock first; then request run 20 with cache `riptide-live-20` (and
`-RealDevice`).

## Acceptance

- The first live failure is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (21 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 19 + write-heavy resource | first resource 174 MiB UAV buffer at `0x162f0000`, identified as the translator's constants/skinning span (`0xAE00000`, routine `+0x1e86440`); class WriteHeavy; `RESOURCE-PLACEMENT` refusal; no copy; assert `+0x19f4f58` | `docs/evidence/2026-12-02/2026-12-02-loader-live-19.md`; ADR 0015; ADR 0016 |
| Live run 18 + first resource | increment size 32 accepted; `CreatePlacedResourceX` (slot 133) named; resource policy written | `docs/evidence/2026-12-02/2026-12-02-loader-live-18.md`; `docs/plans/N3-resource-policy.md` |
| Live run 17 + pacing | 33,333 us interval, origin/flip scheduled; no wait; next descriptor increment size | `docs/evidence/2026-12-02/2026-12-02-loader-live-17.md`; ADR 0014 |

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
