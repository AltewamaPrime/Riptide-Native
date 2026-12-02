# 0017: The console descriptor heap is virtual; the title's placement is its CPU shadow

- Status: proposed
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
- Backing the placement is not a plain commit: `VirtualAlloc2(MEM_COMMIT)` and
  `MapViewOfFile3(MEM_REPLACE_PLACEHOLDER)` at the whole size, at the 10 MiB host region,
  and at 64 KiB each all return `ERROR_INVALID_ADDRESS` (`0x1e7`, 487). The console
  reservation is not a committable private range or a replaceable placeholder of those
  sizes.
- The xmem model reports the placement `Mapped` while the host reports `MEM_RESERVE`;
  the pages are soft, not host-backed.

The translator's answer is a virtual heap (`descriptor.rs:2053-2103`): the title's CPU
handle is its own memory (`Memory::zeroed` for an unplaced heap, the placement for a
placed one), and the shader-visible host heap is fed separately. This port has the
placement case.

## Decision (proposed)

1. **Treat the console descriptor heap as a virtual heap.** The title's CPU handle is its
   placement address; the host shader-visible heap is separate. The host heap is
   1,000,000 slots for now; the tail reads a null slot until it is proven used.
2. **Back the placement with committed CPU memory at that address.** The title writes
   there directly, so the memory must exist. The candidate is to release/re-reserve the
   console reservation and commit a private/shared section at the same address, or to
   find the placeholder size that the host accepts (1 MiB and 2 MiB are untested).
   This is the open backing question; the failed attempts are above.
3. **Copy descriptors only where a bind names them.** Descriptor creation writes the
   shadow; `SetDescriptorHeaps` and root descriptor tables copy the named ranges into the
   host heap. This is the cost the translator pays; it must be counted per frame and
   measured, not assumed.
4. **Tail policy.** If the title never writes index >= 1,000,000, the 1M host heap plus a
   null tail is enough and no virtual tail heap is built. If it does, the tail maps to a
   second host heap or the null slot; the bind remap decides. The page watch on the
   placement tail answers this once the placement is backed.

## Cost and risk

- 39,845,888 bytes of CPU shadow + 32,000,000 bytes of host heap per large view heap.
- Descriptor copies at bind: this is the per-draw table cost the native port was trying
  to avoid. The milestone must measure copies/frame, bytes/frame and ms/frame.
- Releasing/replacing the console reservation may affect other title aliases of the same
  pages; the backing method must be proved on the title's own memory, not assumed.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-24.md` (handle assertion)
- `docs/evidence/2026-12-02/2026-12-02-loader-live-29.md` (cap, placement, failed backing)
- `descriptor.rs:2053-2103`, `descriptor/host.rs:2162-2378`
- `docs/REQUESTS.md` (the decision block)
