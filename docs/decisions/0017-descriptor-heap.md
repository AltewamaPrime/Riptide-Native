# 0017: The console descriptor heap is virtual; the title's placement is its CPU shadow

- Status: accepted (2026-12-02, after run 34)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0015 (resources), ADR 0016 (write-heavy backing),
  `docs/plans/N3-resource-policy.md`, `descriptor.rs` / `descriptor/host.rs` in the
  translator

## Context

The first shader-visible CBV/SRV/UAV heap is **1,245,184 descriptors** (39,845,888 bytes
at 32 bytes). D3D12's shader-visible maximum is 1,000,000 (32,000,000 bytes); the last
245,184 descriptors (7,845,888 bytes) have no host heap slot.

Runs 24-29 established the heap's shape:

- The console `CreateDescriptorHeap` description is followed by a **placement**
  `{ address: u64, size: u64 }`. The title passes `address = 0x37e70000` (run 29) and
  `size = 39,845,888`, exactly `count * 32`.
- The title's wrapper compares the CPU handle it receives with the placement address and
  hits `int3` when they differ (run 24: `D3D12Core` accepted the heap, then
  `game_scarlett_master.exe+0x1cf336c`, `r14 = host handle`, `rbx = placement`). The
  CPU handle **must be the title's 32-bit placement address**, not a host pointer.
- The placement is `MEM_RESERVE` on the host at creation (`state=0x2000`, `protect=0`).
  The title writes the first descriptor at `0x37e70000` and faults with a write access
  violation (runs 25-27, 29). The descriptor heap's CPU memory is not backed.
- The host 1,000,000-slot heap is accepted (runs 24-29). Its host GPU handle is valid.
  The cap itself is not the failure.
- Backing the placement is not a plain commit of the **logical** size: `VirtualAlloc2
  (MEM_COMMIT)` and `MapViewOfFile3(MEM_REPLACE_PLACEHOLDER)` at 39,845,888 bytes, at the
  10 MiB host region, and at 64 KiB each all return `ERROR_INVALID_ADDRESS` (`0x1e7`,
  487). The logical size is not the reservation.
- The xmem model reports the placement `Mapped` while the host reports `MEM_RESERVE`;
  the pages are soft, not host-backed.

Run 34 resolved the reservation size:

- The title's own `XMemVirtualAlloc` for the placement is **10,485,760 bytes**
  (`DESC-HEAP-RESERVE ... record=Some(Reservation { size: 10485760, placeholder: false })`).
  The `placement.size` field remains 39,845,888: it is the **logical** shader-visible
  heap, not the CPU shadow allocation.
- The first 10 MiB is the contiguous, allocation-owned shadow. The next region at
  `placement + 10 MiB` has a different `AllocationBase` (`MEM_RESERVE`), and the 174 MiB
  constant resource starts at `placement + 11 MiB` in both runs 33 and 34. Counting those
  regions as "committed" made the earlier run-30/33 probe lie and armed guards on another
  resource.
- The title writes all 2,560 pages (10,485,760 bytes) and stops: 327,680 non-zero
  32-byte slots, max index **327,679**, no write at or past `placement + 10 MiB`
  (`DESC-INDEX-MAX`, no `DESC-SHADOW-AV`). The samples are the heap's free-list
  initialisation (slot 0 = 1, slot 1 = 2, ..., last = `0xFFFFFFFF`), so the free list
  covers exactly the 327,680 slots the shadow can hold.
- No tail slot (index >= 1,000,000) was touched; the logical tail is not shadow and is
  reported `DESC-HEAP-TAIL unbacked`.

The translator's answer is a virtual heap (`descriptor.rs:2053-2103`): the title's CPU
handle is its own memory (`Memory::zeroed` for an unplaced heap, the placement for a
placed one), and the shader-visible host heap is fed separately.

## Decision

1. **Treat the console descriptor heap as a virtual heap.** The title's CPU handle is its
   placement address; the host shader-visible heap is separate. The host heap is
   1,000,000 slots; the logical console tail reads a null slot until it is proven used.
2. **Back the placement with the title's own contiguous allocation, not the logical
   size.** `commit_range` walks from the placement while `AllocationBase == placement`;
   it commits each owned `MEM_RESERVE` child and stops at the first foreign allocation.
   The result is `PlacementShadow { backed, logical }`; `backed` is what the title can
   write. A zero `backed` is the named `DESC-HEAP-BACKING` failure. Run 34's backed size
   is 10,485,760 bytes.
3. **Copy descriptors only where a bind names them.** Descriptor creation writes the
   shadow; `SetDescriptorHeaps` and root descriptor tables copy the named ranges into the
   host heap at the same index (identity slots). The copy is counted per frame and
   measured in bytes and microseconds; it is not assumed.
4. **Tail policy is measured.** The logical tail is unbacked and is not watched. The
   host heap is 1,000,000 slots; the title's shadow has 327,680 slots. Indices above
   327,680 are outside the title's own allocation and are a bug to copy, not a reason to
   build a virtual tail heap. `tail_write_pages=0` in run 34.
5. **A handle outside the shadow fails by name.** `DESC-SHADOW-BOUNDS` is the API-boundary
   refusal for any descriptor handle whose byte offset is outside the contiguous,
   allocation-owned shadow. It is the lower end of the tail policy; the upper end is the
   existing tail watch (unbacked in run 34). A bad index must not silently touch the next
   committed region, which in runs 33-34 was the 174 MiB resource at `placement + 11 MiB`.

## Rejected: virtual tail heap (by measurement)

The virtual tail heap is **rejected by measurement**, not by preference. Run 34 wrote
the whole shadow and nothing above it:

- shadow: **10,485,760 bytes** = **327,680** slots at 32 bytes;
- slots written: **327,680** (`nonzero=327680`), max index **327,679**;
- `tail_write_pages=0`; the logical tail at `placement + 32,000,000` is unbacked and was
  never written;
- the next committed region is the 174 MiB resource at `placement + 11 MiB`, so a write
  above the shadow would be corruption of another allocation, not a tail descriptor.

A virtual tail heap would therefore be a large mechanism for a range the title never
writes. The identity-slot model plus `DESC-SHADOW-BOUNDS` is the measured answer. The
shadow's **content** format is decided separately in ADR 0018 (host-format descriptors,
copy on bind; no console -> host translation on the current evidence).

## Cost and risk

- **10,485,760 bytes** of CPU shadow (measured in run 34), not 39,845,888.
- **32,000,000 bytes** of host heap per large view heap (the 1,000,000-slot cap).
- Descriptor copies at bind: the per-draw table cost the native port was trying to avoid.
  The milestone must measure copies/frame, bytes/frame and ms/frame.
- A write past `placement + backed` is named `DESC-SHADOW-AV`; it is a real access
  violation and must not be swallowed. The title's own initialisation crash (runs 29-34,
  same dump and loader breakpoint at `+0xcc2834`) is separate and predates the backing.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-34.md` (10 MiB shadow, max index
  327,679, free-list samples, no tail writes, no boundary AV)
- `docs/evidence/2026-12-02/2026-12-02-loader-live-29.md` (cap, placement, failed backing)
- `docs/evidence/2026-12-02/2026-12-02-loader-live-24.md` (handle assertion)
- `descriptor.rs:2053-2103`, `descriptor/host.rs:2162-2378`
- `docs/REQUESTS.md` (the decision block; superseded by the measured shadow)
