# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Process (non-negotiable)

Read `PROCESS.md` and this file at the start of every turn.

- **No blocking question dialogs.** Not the `question` tool, not an OpenChamber answer
  page. A decision that needs a human goes in `docs/REQUESTS.md` with the question,
  options, recommendation, cost and default.
- **Take reversible, cheap recommendations** and label them (`DECISION-DEFAULT`). The
  maintainer overrides later; they do not unblock the work at 4am.
- One title instance; check `public-v082/tools/game.lock`; launch only through
  `tools/run-bounded.ps1`. No game data in the repository.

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

Run 19 (`docs/evidence/2026-12-02/2026-12-02-loader-live-19.md`) identified the first
resource: a **174 MiB write-heavy buffer** at VA `0x162f0000`, the translator's
constants/skinning span (`0xAE00000`, routine `+0x1e86440`). The `0xae00000` traffic line
is an upload source, not a readback; the title writes 17 MB a frame in ~600 pieces
(`port.rs:20-21`). CPU reads of GPU-written bytes are unproven.

Run 22 (`docs/evidence/2026-12-02/2026-12-02-loader-live-22.md`) implemented ADR 0016
slice 1 and created a real 174 MiB GPU-local resource: VA `0x239c0000`, host
`0x2f2c29be260`, GPU `0x12000000`, size `0xae00000`, alignment `0x10000`. The page watch
is pending because the title creates the resource before mapping its pages (`MEM_RESERVE`);
it arms on `XMemMapPhysicalPages` and requires the whole range. No CPU touch was reached.

Runs 24-34 (`docs/evidence/2026-12-02/2026-12-02-loader-live-34.md`) measured the first
descriptor heap. The title asks for **1,245,184** shader-visible CBV/SRV/UAV descriptors;
the host accepts a **1,000,000**-slot heap (`DESC-HEAP-CAP`), and the host GPU handle is
valid. The console description carries a **placement** `{address, size}`: run 34's is
`0x204b0000`, `39,845,888` logical bytes. The title's own allocation for the CPU shadow is
**10,485,760 bytes**; the title wrote all 2,560 pages / 327,680 slots, max index
**327,679**, and stopped. The samples are the heap's free-list initialisation
(1, 2, ..., `0xFFFFFFFF`), not live descriptors. No tail slot was touched; the logical
tail is unbacked and is not watched. The next 10 MiB region belongs to another allocation
(`0x20eb0000`), and the 174 MiB resource starts at `+11 MiB`; the earlier count had
treated those foreign regions as committed.

ADR 0017 is accepted with run 34: identity slots + copy-on-bind. The host heap stays
1,000,000 slots; a bind copies only the named 32-byte ranges from the shadow to the host
heap at the same index.

Two host ABI fixes from this slice: `GetResourceAllocationInfo` is `(this, out, ...)`,
and `GetCPUDescriptorHandleForHeapStart` / `GetGPUDescriptorHandleForHeapStart` are
`(this, out)` with a hidden result pointer. Both were found from dumps.

Bind-only: **31 HLE / 463 host / 72 title / 21 missing**, 21 traps. Tests: 76.


## One next action

**Treat `+0x247af2d` as the virtual-memory/page-table model (N1/N2), not a D3D12 slot.**
Run 68 read the values: `low=0x0 high=0x4000000 span=0x4000000 global=0x0
span_plus_global=0x4000000 limit=0x1fffff`. The global is zero; the range is the title's
64 MiB constant. The check is `64 MiB <= 2 MiB`.

Static scan of the title image: the global at `run.exe+0x75e6ff0` has five direct
references; the only store is the shutdown's zero at `0x248d944`. There is no direct
nonzero store in `.text`; the global is a trace-session pointer, zero because the session
was never established. `0x5c8f990` only registers `(callback 0x56a2a60, range, object)`;
it does not modify the range. `0x247ad10` is the title's GPU trace/telemetry buffer
registration, called from the initialiser and the shutdown.

The HLE's `D3D12ConfigureVirtualMemoryX` returns host user space; `XMemVirtualAlloc`
reserves one `VirtualAlloc2` block and only aligns to 2 MiB for `PAGES_2M`. The 2 MiB
limit is a console page-table block, and the title's trace buffer expects that model.

1. Settle the console page-table block contract (2 MiB vs 4 MiB) and make
   `D3D12ConfigureVirtualMemoryX` return the range `riptide-mem` owns, not host user
   space (ADR 0002, open question).
2. Check the trace-buffer reservation path for a 2 MiB unit; if the title reserves one
   big block, split/align it in the XMem/page-table model, not in the renderer.
3. If the nonzero writer of `0x75e6ff0` must be named, use an opt-in hardware write
   watchpoint; the static scan says it is not a direct title store.
4. Keep `RIPTIDE_VIEW_EQUALITY=1` for any new view path. Do not change the resource or
   descriptor path for this assert.
5. No bind copy. The bind remains unproven (0 draws, 0 executed binds, 0 descriptors
   copied).

No run is approved by this file; request one with the lock free.

## Acceptance

- The first live failure is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (21 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Span assert scoped to N1/N2 | `low=0 high=0x4000000 span=0x4000000 global=0`; the only direct store is the shutdown zero at `0x248d944`; `0x5c8f990` registers a callback and does not touch the range; this is the trace/telemetry + page-table model, not a D3D12 slot | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADRs 0002/0003/0004 |
| Console slot 127 + resource wrapper | translator `create_committed3` is committed; host Device10 slot 76; two 3840x2160 back buffers created, views accepted, back-buffer SRV `equal=true`; raw pointer fixed by wrapping | same evidence; ADRs 0019/0020 |
| Slot audit + equality + slot 25 | `mod pc` named host slots; placed SRV/UAV equality true; slot 25 real size clears `0x344196` | same evidence; ADR 0019 |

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
