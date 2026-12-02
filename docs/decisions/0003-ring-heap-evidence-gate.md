# 0003: The ring heap contract comes from the XMem trace

- Status: accepted for the placement contract; N2 implementation waits on N0/N1
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Supersedes: the 2026-12-02 snapshot-first draft of this ADR. The XMem trace is now
  the primary evidence; the A/B/C snapshots are optional and only for temporal content.

## Context

The trace is `C:\Users\Nix\Desktop\VIctory-research\traces\2026-12-02\xmem-boot.jsonl`
(29.5 MB, 189,914 lines, 37,142 call records, frames 0..5790). It is profile Xbox
Series X, title `game_scarlett_master.exe`, sha256
`e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993`, layer build
`883ba64b...`. The raw trace stays outside the repository; the derived analysis is
`docs/evidence/2026-12-02/2026-12-02-xmem-trace-analysis.md`, produced by
`tools/analyze_xmem_trace.py`.

Two schema notes matter when reading it:

- The JSON has a record-level `kind` and an XMem argument `kind`. A parser that keys
  on `kind` loses the call records whose argument is also `kind` (for example
  `XMemVirtualAlloc`). The analyzer keys on the presence of `fn`.
- The file has 189,914 lines but 37,142 call records; the rest are other record kinds.

This trace settles the ring better than the three-snapshot plan would have. The
snapshots are no longer on the critical path; they can only answer a temporal
question the trace does not.

## What the trace shows

| item | trace |
|---|---|
| `D3D12ConfigureVirtualMemoryX` | 1 call, frame 0: flags `0x0`, `page_table_pages: 4`, `preserved_bytes: 0`, `lowest 0x10000`, `highest 0x7ffffffeffff`, HRESULT 0 |
| frame 0 calls | 37 total: `XMemVirtualAlloc` 15, `XMemAlloc` 7, `XMemMapPhysicalPages` 6, `VirtualFree` 4, `XMemAllocatePhysicalPages` 3, `D3D12ConfigureVirtualMemoryX` 1, `XMemMapPhysicalPagesScatter` 1 |
| totals | `XMemMapPhysicalPages` 36,152; `XMemMapPhysicalPagesScatter` 909; `XMemAlloc` 30; `XMemGetWorkingSetStatistics` 24; `XMemVirtualAlloc` 19; `VirtualFree` 4; `XMemAllocatePhysicalPages` 3 |
| frees | `XMemFree` 0, `XMemFreePhysicalPages` 0 |
| 185 MB reservation | 193,986,560 bytes at `0x1e7a0000` (seq 11, frame 0), kind `0x42000`, flags `0x7`; split into five placeholders `0x1e7a0000` (10 MiB), `0x1f1a0000` (1 MiB), `0x1f2a0000` (27 MiB), `0x20da0000` (47 MiB), `0x23ca0000` (100 MiB). **This is not the ring.** |
| boot maps | 6 calls: the five placeholders above (160, 16, 432, 752, 1,600 pages) and one 99,776-page map at `0x1c00000000` (6.09 GiB). None is the ring. |
| ring reservation | 2,368,864,256 bytes at `0xe1fe00000` (seq 126, frame 89), kind `0x20402000`, flags `0x23` |
| ring maps | 36,146 `XMemMapPhysicalPages` calls, every one `n = 1`, **all at frame 89** |
| ring virtual set | `0xe1fe00000 .. 0xead110000` (last page start), 36,146 unique addresses, contiguous by `0x10000`, 2,259.125 MiB; **call order is not ascending** |
| ring physical pool | 6,345 unique page numbers `1,048,576 .. 1,150,080`, contiguous by 16, 396.5625 MiB; 29,801 aliases; reuse distribution 1x:1, 2x:507, 3x:415, 4x:759, 5x:1,556, 6x:663, 7x:1,130, 8x:938, 9x:214, 10x:32, 11x:128, 12x:2 |
| boot physical allocations | 11,360 pages from `1,048,576`; 2,960 from `1,233,336`; 99,776 from `1,277,696`. The ring uses the first 6,345 pages of the first allocation. |
| scatter | 909 calls (1 boot, 908 world): 75,822 non-zero mappings and 40,793 zero/unmap entries. A separate mapping path; not part of the 36,146. |

The earlier note that the 185 MB reservation was at `0x34310000` is not this run. The
title passes `base = null`; the address is allocator-chosen. The trace's
`0x1e7a0000` and `0xe1fe00000` are expected values for this run, not title-requested
constants.

## The hypothesis: shape confirmed, object and mechanism corrected

Confirmed in shape: the ring is a **contiguous virtual reservation consumed in 64 KiB
page units**, not a fixed set of separately allocated objects.

> **Warning: do not replay sorted addresses.** The set is contiguous; the call order
> is not. A replay built from sorted addresses produces the same set and a different
> history. Use trace order.

The earlier reading "36,152 maps across the world" conflated the total with the 36,146
single-page maps. Six of the 36,152 are boot maps; the 36,146 single-page maps all
occur at **frame 89**. It is one placement, not churn.

Corrected in object: the 185 MB reservation is not the ring. It is the 32-bit
graphics heap, split into five placeholders. The ring is the **2,259.1 MiB run at
`0xe1fe00000`**.

Corrected in mechanism: the 2,259.1 MiB is virtual, not physical. The run is backed by
**6,345 physical pages (396.6 MiB)**, mapped 36,146 times with 29,801 aliases. The
mapping is a one-time setup at frame 89, not a per-frame physical bump. The map order
is trace-specific: the first 6,345 calls use each unique physical page once, then later
chunks reuse subsets (4,256, 4,299, 3,887, 5,255 unique pages in the next chunks), so
there is no simple fixed-period slot cycle to derive. "NATIVE_RING_ORDER" is the trace's
order, not a stride we can infer.

## Ring or streaming arena?

The discriminator is **physical page reuse**. A pure streaming arena would allocate a
new physical page for each new virtual page (or grow the pool); this run maps 36,146
virtual pages onto 6,345 physical pages. That is a pooled/aliased arena, not a pure
stream.

What the trace still cannot say is whether the pool is **temporally** reused: all
36,146 maps happen at frame 89, there are no frees, and there are no further
single-page maps. To call it a ring rather than a static aliased pool, we need a
read/write or content trace over frames showing the same physical/virtual pages being
rewritten or read in a cycle. The three snapshots would only help with that temporal
question; they are optional for placement.

The 909 scatter calls are a separate path. They map and unmap many pages (including
zero page numbers) and must not be mixed into the 36,146-page count.

## The temporal question is parked

The maps happen once and never free, so "is it a ring" only matters if something
rewrites those pages. It would be settled by either (a) a **read/write trace over
frames** showing the same virtual/physical pages rewritten or read in a cycle, or
(b) a **session long enough to wrap or free**. It is not needed for N0 or N1. Park it
until N4/N5, or until such a trace is cheap; N2's placement contract proceeds on the
static aliased pool and does not depend on the answer.

## N2 acceptance

Replay the captured trace through our runtime and reproduce the placement exactly: the
boot sequence (`D3D12ConfigureVirtualMemoryX` with `page_table_pages: 4`; the 15
frame-0 `XMemVirtualAlloc`; 3 physical allocations; 6 boot maps; 1 boot scatter; 7
`XMemAlloc`; 4 `VirtualFree`), then at frame 89 the 2,366,864,256-byte reservation at
`0xe1fe00000` and its 36,146 single-page maps **in trace order**, yielding the same
virtual set `0xe1fe00000..0xead110000`, the same 6,345 physical pages
`1,048,576..1,150,080` (396.6 MiB), the same 29,801 aliases and mapping states, no
physical frees, and the 909 scatter calls handled separately - with no copy on the
path. The snapshots are optional; only a read/write trace can prove temporal ring
reuse, and until then the object is a static aliased pool, not a proven ring.

## What would change the contract

- A longer session that wraps, frees, or remaps the same virtual pages.
- A read/write or content trace showing the 6,345-page pool rewritten in a cycle.
- A second run with a different `0xe1fe00000` base or a different pool size; both are
  allocator-chosen, so the replay must treat the recorded addresses as expected
  values.
- A scatter trace that turns out to feed the same ring; the current trace keeps the
  two paths separate.


## Scope note (2026-12-02, run 68)

> **Superseded by the 2026-12-02 #13 probes (runs 78/81).** The title does set the word:
> the deferred mapping callback `0x56a2a60` writes it at `0x56a2aca`. The word is the
> **0x283 pool sub-block cursor**, not a missing trace session; see the amendment at the
> end of this file and `docs/evidence/2026-12-02/2026-12-02-pool-probe.md`.

The `+0x247af2d` assert is not a D3D12 slot. Run 68 read `low=0`, `high=0x4000000`,
`span=0x4000000`, `global=0`; the check is `64 MiB <= 2 MiB`. The global at
`game_scarlett_master.exe+0x75e6ff0` is a trace-session pointer in `.data` BSS, zero at
the fault; the only direct title store is the shutdown zero at `0x248d944`, and there is
no `lea`, immediate or data pointer to it. The title image cannot set it nonzero.

This is a **canary for a missing console loader/runtime trace session**, not a page-table
size policy. Scope it as a boot instrument (trace/telemetry or loader fixup), not as an
N1/N2 ring-heap/page-table change; see ADR 0021. Do not force a 2 MiB split through the
renderer or the page table for it.

## Amendment 2026-12-02 (#13): N2 is un-parked - the global is the 0x283 pool cursor

The translator probe measured the 0x283 pool's host block at `0x21d02000000` (114 MiB)
and the global `0x21d04010000` at **+0x2010000** inside it. The native probe measured the
same pool at `0xd49400000`; the port-relative sub-block is `0xd4b410000`. The title's
deferred callback `0x56a2a60` aligns its argument to 64 KiB and advances the cursor; it
writes `[0x75e6ff0]` and the range's `[r8]` itself. Run 81 invoked it at all 1024 64 KiB
boundaries; it wrote `0xd4b410000` and advanced the cursor to `0xd4f410000`, and the
`+0x247af2d` assert was not reached.

This is the **N2 pool sub-block cursor**, not a trace resource and not a page-table size
policy. N2 is un-parked for this slice; no copy fallback. The dispatcher is gated by
`RIPTIDE_POOL_DISPATCH` while the registration hook is diagnostic; making it default is
the next step.
