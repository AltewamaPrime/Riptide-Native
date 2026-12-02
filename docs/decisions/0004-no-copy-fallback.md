# 0004: No copy-based fallback; N2 is a core milestone

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Supersedes: the 2026-12-02 fallback statement ("copy instead of place, slower but
  running"); it also narrows ADR 0003's acceptance - the XMem trace is now the primary
  evidence, the A/B/C snapshots are geometry evidence.
- Amendment 2026-12-02: the XMem trace exists (ADR 0003). It is the primary contract;
  the A/B/C snapshots are optional and only for temporal content. The no-copy decision
  and the trace-replay acceptance are unchanged.
- Amendment 2026-12-02 (#13): N2's first live slice is the 0x283 pool's 64 KiB sub-block
  cursor and the registered mapping callback (`0x56a2a60`, writes `0x75e6ff0`). It is a
  pool cursor, not a trace resource; no copy fallback. See ADR 0003's amendment and
  `docs/evidence/2026-12-02/2026-12-02-pool-probe.md`.

## Context

An earlier fallback said: if the ring never reveals itself, copy instead of placing -
slower, but running. The maintainer has explicitly rejected that as an architecture.
The reasons are measurements, not taste:

- The translator already runs this title by copying: about **110 MB a frame** and
  **20-30 ms of an 83 ms frame** (maintainer measurement, 2026-12-02). The 83 ms frame
  and the CPU-bound split are in `public-v082/docs/riptide-hard-roads.md:10-25`. A
  native repository that copies would reproduce the exact wall this project exists to
  remove, with better branding.
- "Native" has two layers: **who owns the code** (ours, either way) and **the memory
  model** (copy versus placement). Only placement removes the cost. Owning the code
  and then copying is a translation layer with a new logo.
- The maintainer's rule, in their words: **"we do not care how long it takes; we care
  about quality and speed. Do not trade permanent slowness for a shorter path."**

The evidence is also better than the page diff alone. The translator intercepts **all
12 `XMem*` functions** (`victory-hle/src/modules/xmem.rs:2781-2810`; the title imports
all 12, `docs/evidence/2026-12-02/2026-12-02-exe-import-census.md`), so it can log the
title's real ABI traffic: every allocation, map, unmap and free, with sizes,
alignments, flags and returns. That is the contract from the title's own calls,
stronger than any inference from page diffs.

## Decision

1. **N2 is core, not an optimization.** Placement is part of what "native" means here.
2. **No copy-based fallback as an architecture.** It may not be the design, the
   default, or the thing that makes N2, N4 or N5 "work".
3. A copy path may exist only as a **temporary, clearly labelled debugging mode** used
   to isolate a fault in something else. It must be off by default, behind one switch,
   log that it is on, and never appear in an acceptance result. If a later milestone
   only works with it on, that milestone is not done.
4. **N2 acceptance** becomes: the translator XMem trace replays through our runtime
   to the **same addresses and the same mapping states**, with **no translator-side
   copy** on the path. The runtime's own trace for the same session is a cross-check
   that the same calls and states occur naturally; it is not a substitute for
   replaying the translator trace.

## Evidence order

1. **XMem call trace** from one boot + world session. This is the primary contract:
   function, arguments, returns, ordering, and when placeholders become physical.
2. **Three arena snapshots** (optional; only if a temporal question remains): standing,
   later, camera rotating, for content that changes without a map call. They are not
   needed for the placement contract, because the trace shows the virtual set and the
   physical aliases.
3. **The contract and the implementation**, tested by replaying the trace: the same
   calls in the same order must produce the same addresses and the same mapping
   states.

The trace is the primary evidence for placement. The snapshots are optional and can
only add temporal content; they are not needed for the placement contract.

## Trace requirements

One run, boot through the world, with a monotonic clock. Fields per call:

| field | why |
|---|---|
| run id, build hash, session/frame number, boot vs world | ties the trace to the dump and the build |
| thread id, monotonic timestamp, sequence number | ordering and concurrency |
| function name | one of the 12 `XMem*`, plus intercepted `VirtualAlloc`/`VirtualFree`/`VirtualQueryEx`/`VirtualProtect` |
| calling address (return address) and module + RVA | names the call site; cheap and worth it |
| every argument, including arrays | `base`, `size`, `kind`, `flags`, `protect`, `attributes`, `n`, page-number arrays, address arrays, `which`, `kind`/`size` |
| every return and out value | pointer/BOOL, out count, out page array, out `WorkingSet`, `lowest`/`highest` |
| mapping state at each map/unmap/free | the page number and state per address, or enough to derive it |
| `D3D12ConfigureVirtualMemoryX` inputs and outputs | flags, page_table_pages, preserved_bytes in; lowest/highest out |

The returned addresses matter. Many calls pass `base = null`, so the address is chosen
by the allocator. If the trace is to replay to identical addresses, the record must
include the returned address as an **expected value**, not a hint; our allocator
either reproduces it or we adjust its policy and the replay fails loudly. We do not
silently accept a different address.

## Trace source

**Our runtime can emit this trace itself once the loader and the XMem export layer
exist**, because our runtime implements the 12 exports and sees every argument and
return. That will be the authoritative acceptance artifact, because it records our own
addresses and states.

**But N0 is first, and waiting for our runtime would serialize N2 behind it.** The
translator already intercepts all 12 functions, so take the **first trace from the
translator now**. It gives the title's calls, arguments, order, sizes, flags and
returns; the returned addresses are translator-specific and must be labelled as such.
Use that trace to write the contract and as the **first replay target**: the same
calls, through our runtime, must produce the same addresses and states. When our
runtime exists, it also emits its own trace for the same session; that is a
**cross-check** that the runtime naturally produces the same calls and states, not a
substitute for replaying the translator trace.

## Consequences

- N2's evidence now exists: the trace is analysed in ADR 0003. The implementation
  waits on N0 and N1. A re-scope to a smaller object is allowed if the evidence says
  so; a copy architecture is not.
- N1 is unchanged: it is the page table the trace exercises.
- N0 is unaffected and still first. The first loader artifact logs the XMem call
  sequence anyway, which is the same data as the trace.
- ADR 0003's A/B/C snapshots are optional, only for temporal content. Its "re-scope or
  merge into N1" language is constrained by this ADR: re-scope yes, copy fallback no.
- Any copy mode that ever appears must be a single switch, off by default, with a log
  line and a counter, and must never be in an acceptance result.

## Revisit

If the trace shows the title itself copies the ring (rather than mapping physical
pages), then placement is not applicable to that object. That is a finding to write
down and re-scope, not a licence to add a copy layer of ours.
