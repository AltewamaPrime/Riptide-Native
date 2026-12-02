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
- **Public claim before work.** At the start of every turn run `tools/claims.ps1`
  (or `gh issue list --state open --json number,title,labels`) and inspect every
  issue labelled `claim` **or titled `[claim] ...`**. Do not start a slice/file claimed
  by someone else; open a claim issue before a new slice and keep its status current.
  The protocol is pinned in #12; our current claim is **#13 Trace buffer base**. The
  contributor owns **#14 Slot 41**, **#15 Proton launcher**, **#16 runner self-AV** and
  **#19 DStorage (#4)**; do not take them.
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

**The 0x10000 callback allocation is not the trace base; the trace base is a 64 MiB GPU-side
host block.** Runs 76/77 instrumented the exact writer and the allocation:

- The `XMemVirtualAlloc` at `+0x24786be` is `base=0 size=0x10000 kind=0x20401000
  flags=0x283 protect=0x42404` on ThreadId(4), result **`0xdd2b00000`**; it is stored at
  `title+0x75e7020`/`0x75e7028`, not at `0x75e6ff0`.
- `title+0x75e6ff0` is written only by `0x56a2aca` inside `0x56a2a60` (the deferred trace
  callback); a software hook shows the callback is **registered** at `0x247ad64` but
  **never invoked**, and no guard-page exception occurs.
- The translator's run 73 has the same `0x10000 -> 0xdd2b00000` XMem line; its
  `0x84010000` appears immediately after `victory_gpu::copystat: a block of ours of 64 MB
  or more made ... mb=64`, followed by the trace arrays. So the base is the GPU side's
  **64 MiB host block**, not the 0x10000 XMem allocation.
- Our port makes no 64 MiB host block in the trace path; the span stays
  `low=0 high=0x4000000`, so `+0x247af2d` fires before that block exists.

Next, instrument/implement the **64 MiB host shadow for the trace resource** in the D3D12
resource path (`hle/d3d12_xs.rs` / `hle/resource_watch.rs`), and the trace callback dispatch
that commits it. The assert's span depends on the trace region's commit cursor, not on the
global directly; do not fake `0x84010000` and do not skip the check.

Per the maintainer, no new diagnostic run until #17/#18/#7/#8 merge and this tree is clean;
pull before the next run. No slot 41, no storage (#19), no other claims; no fake session, no
2 MiB split, no renderer change, no blind resume. Keep the first-chance VEH first and
`RIPTIDE_VIEW_EQUALITY=1` for new views; no bind copy, 0 draws.

## Acceptance

- The first live failure is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (21 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Callback allocation + runs 76/77 | Hook proves `0x56a2a60` is registered at `0x247ad64` but never invoked; no guard faults; `0x10000` XMem is `0xdd2b00000` (same as translator) and is not the base. Translator's `0x84010000` follows a 64 MiB `victory_gpu::copystat` block, so the base is the GPU-side 64 MiB host block. No 64 MiB block in our trace path; assert span still `0x4000000` | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0021 addendum |
| Task queue provider + run 74 | Real `073b7dcb` XTaskQueue/XAsync provider from the translator's `xasync.rs`; 98 tests, clippy; run 74 trace count 2, arrays `0xd0191ec00`/`0xd0191ed80`, but global `0x0` and `+0x247af2d` still reached. Necessary, not sufficient; #10 collision noted | same evidence; ADR 0022 |
| Static call-site + run 73 | `0x247942b` on the only success path; translator executes it; global `0x84010000`, count 2, arrays `0x191ec00`/`0x191ed80` | same evidence; ADR 0021 |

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
