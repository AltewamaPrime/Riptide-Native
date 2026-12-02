# 0016: Write-heavy resources are GPU-local with a watched, counted sync

- Status: accepted (2026-12-02)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0002 (page table), ADR 0004 (no copy fallback), ADR 0015 (resource
  policy), `docs/plans/N3-resource-policy.md`, `victory-gpu/src/port.rs`,
  translator journal (`public-v082/docs/riptide-journal.md`, cited below as
  `riptide-journal.md`)

## Context

Run 19 reached `CreatePlacedResourceX` (device slot 133) with a 174 MiB buffer at title VA
`0x162f0000`:

```text
dimension=1 width=182452224 height=1 depth=1 mips=1 format=0
flags=0x20004 console_layout=1 initial_layout=0xffffffff
```

The classifier called it write-heavy because `0x4` is `ALLOW_UNORDERED_ACCESS`, and the
named `RESOURCE-PLACEMENT` failure was returned (`docs/evidence/2026-12-02/2026-12-02-loader-live-19.md`).

### The buffer is the translator's constants/skinning span

The cross-reference is exact, not a size coincidence:

- `182,452,224 = 0xAE00000 = 174 MiB`.
- `victory-gpu/src/port.rs:4-5` identifies the routine at image `+0x1e86440` as the one
  that reserves the 185 MB graphics heap. Our call returns to `+0x1e86853` and the call is
  at `+0x1e8684c`, inside that routine.
- `port.rs:15-18`: the title's 174 MB buffer at `0x34e10000` is "where its ring of
  constants lies, and what the skinning passes write through one view of all of it". It
  sits at `+0xB00000` in the 185 MB stretch at `0x34310000`; `0xB00000 + 0xAE00000 =
  0xB900000` (185 MiB). Our VA `0x162f0000` is consistent with the same layout (stretch
  base `0x16240000`).
- The UAV flag matches the skinning passes that write through the one view.

### The traffic line is an upload source, not a readback

`copystat.rs:186-188` defines `RANGES` as "per source range (start, length): copies, bytes,
microseconds, memory type"; `copystat.rs:1423-1435` prints it as
`copied from {src:#x}+{len:#x}`. So `0xae00000` in that line is the **range copied from**:
title memory to the card. The `bytes` column is what actually moved. The line the
maintainer quoted (a live translator log, outside this repository) showed ~1.2 MB a
frame; `port.rs:20-21` describes 17 MB a frame in ~600 pieces.

Copy-back is a separate statistic: `COMPARED` / `Shadow::copy_back`
(`copystat.rs:283-289`, `shadow.rs:4005-4076`) counts "the bytes of it written back to the
title", and it writes only bytes that differ. The journal records 87 MB / 23 ms of
copy-back at 9k+ draws (`riptide-journal.md:237-240`); the maintainer's run showed ~20 ms
of an 83 ms frame. That is the cost at stake.

### CPU access: writes proven, reads unproven

- **Writes are proven.** `port.rs:20-21`: "the title's writes found and sent up (17 MB a
  frame in ~600 pieces)". The upload source range is the 174 MiB span.
- **Reads are not proven.** GPU-only copyback was rejected because "our shadow model has
  **no CPU-read hook** ... the title reads title memory directly through data pointers, and
  the copy-back *is* the sync. Skipping it would serve stale bytes with no detection"
  (translator journal, `public-v082/docs/riptide-journal.md:222-240`; cited below as
  `riptide-journal.md`). The copy-back is defensive; it is not evidence that the
  title reads this particular buffer. The journal says outright that "which buffers the
  title never reads" is something the translator "cannot observe" (`:239-240`).

So the user's first case ("the title only touches it from the GPU") is false: the title
writes it on the CPU. The third case ("the title reads it back on the CPU") is open, and
it is exactly the case that decides how much copy-back is physically required.

### In-place is exact but measured slow on this span

`riptide-journal.md:355-372` is the measurement of `VICTORY_PORT_CONSTANTS=1`, which placed
this same 185 MB stretch:

- copies 96.6 -> 46.6 MB and prepare 37 -> 27 ms (the CPU half worked);
- GPU wait 1-3 -> 87-90 ms, card 46% -> 88-92% busy, fps at 6k+ draws 18.9 -> 7.6
  (2.5x worse);
- cause: the GPU reads the placed heap out of host memory over PCIe on every draw;
  latency, not bandwidth. Verdict: never use it on this machine.

## Decision

1. **Write-heavy resources are real host GPU-local resources.** The title VA is a key,
   not the memory the CPU reads; the host resource's GPU address is what views and
   commands use. For now this is a committed `D3D12_HEAP_TYPE_DEFAULT` resource.
2. **CPU writes are watched, not assumed.** A page watch over the title range detects the
   first write to a page; dirty pages are uploaded before the next GPU use. There is no
   full-range compare and no blind per-frame copy of 174 MiB.
3. **CPU reads are watched and served.** A read of a page the GPU wrote triggers a
   counted copy-back after the producing fence, then the instruction re-executes. There
   is no unconditional copy-back; the counter is the number that says how much of the
   translator's copy-back is actually required.
4. **In-place placement of this span is rejected by measurement, not only by policy**
   (`riptide-journal.md:355-372`; ADR 0015).
5. **`GPU_UPLOAD` is not used to dodge the copy.** The title writes its VA, not a `Map`
   pointer; a GPU_UPLOAD heap would still need a copy from the title VA, and the
   translator's write-combined attempt produced flicker and broken faces
   (`riptide-journal.md:373-376`, `:412-414`).
6. **Every moved byte is counted and named** (`upload`, `readback`). No silent copy, no
   debug stand-in.

## Why this is not simply the translator again

- The translator's copy-back is blind: it scans declared ranges after submissions and
  compares them (`shadow.rs:4026-4073`), because it has no read hook
  (`riptide-journal.md:226-233`). We own the title's page table (`riptide-mem`, `xmem`),
  so read and write faults are observable. Copy-back becomes demand-driven and counted;
  the upload becomes dirty-page sized.
- The host resource is the real resource; there is no shadow object graph, no per-draw
  rebuild, and no descriptor copy.
- The GPU keeps reading GPU-local memory, the one property the in-place run proved matters
  (`riptide-journal.md:363-371`).

The honest limit: the title's CPU-written bytes still have to cross PCIe to reach
GPU-local memory. That copy is physics, not translation. What this ADR removes is the
*unconditional* copy-back and the full-range scan, and it turns "how much is required"
into a counter instead of a guess.

## Staging

The sync engine needs `ExecuteCommandLists`, which the loader has not reached: run 19 still
reports `draws=0 dispatches=0 copies=0`, and every command list so far is created and
closed without execution. Therefore:

- **Slice 1 (run 20):** create the GPU-local resource for the write-heavy class, install
  the page watch over the title range, return the resource, and log read/write faults and
  first-touch pages. No upload or readback yet: no GPU work executes, so no GPU-written
  bytes exist to serve. The run measures the real per-VA access pattern and the next call.
  It makes no frame or image claim.
  - **As built:** one read page and one write page are counted per page for the life of
    the watch; the handler sets a read page read-only so a later write is caught, and does
    not re-arm. The line therefore reports first-touch pages, not per-frame dirty pages.
    `uploads`, `upload_bytes`, `copybacks` and `copyback_bytes` are real counters and stay
    zero until execution; the reason says `no-read-observed` or
    `read-observed-copyback-deferred-no-execution`. `maps` counts CPU `Map` calls
    separately. Every second before the frame marker, and on each logged frame after it,
    the line is `RESOURCE-WATCH ...`.
- **Slice 2 (after execution):** batch dirty pages into the host resource before use, and
  serve observed reads. Re-arming per submission makes the same counters per-interval. If
  the watch cannot be made safe (guard faults on section views, concurrent faults), fall
  back to explicit per-frame sync over the declared range and record why.

## Run 22: the resource is real; the watch waits for the mapping

Run 22 (`docs/evidence/2026-12-02/2026-12-02-loader-live-22.md`) created the resource:

```text
va=0x239c0000 class=WriteHeavy kind=gpu-local
host=0x2f2c29be260 gpu=0x12000000 size=0xae00000 align=0x10000
created_total=1 refused=0 bytes=182452224
```

The title creates the placed resource **before** mapping its pages, so the host range is
still `MEM_RESERVE` at creation:

```text
RESOURCE-WATCH probe ... state=0x2000 protect=0x0 type=0x40000
RESOURCE-WATCH deferred ... requested=182452224
RESOURCE-WATCH pending ... (pages are not committed yet; armed on XMemMapPhysicalPages)
```

`watch_or_pend` keeps the range pending; `xmem::map_pages` calls `on_mapped` after each
`MapViewOfFile3`, and the watch arms only when the whole range is committed. No
`RESOURCE-WATCH armed` line appears in run 22: the title never reached the mapping before
the next call failed. **This is not evidence that the title never touches the buffer**;
it means the touch was not reached. The watch is ready for the first run that maps it.

The next wall is the descriptor heap: the title asks for a shader-visible CBV/SRV/UAV
heap of **1,245,184** descriptors; the host caps it at 1,000,000 and returns
`0x80070057`. The translator's answer is a virtual descriptor heap with a
1,000,000-slot host heap and a null slot (`descriptor.rs:2053-2103`,
`descriptor/host.rs:2162-2378`). That is a separate descriptor-capacity slice, not part
of this resource decision.

One fix from the same slice is worth recording: the host
`GetResourceAllocationInfo` thunk is `(this, out, visible_mask, count, descs)`; the
hidden result pointer is the second argument. The first attempt passed `(out, this, ...)`
and crashed inside `D3D12Core`. The host call now uses the correct order.

## Consequences

- The 174 MiB lives in host VRAM in addition to the title's pages.
- Guard faults cost something; the counters from the first run that maps the range decide
  whether the design holds.
- If the title never reads GPU-written pages, copy-back is zero. If it reads them, the
  count is the required copy-back, measured rather than assumed.
- Runs 20-22 are measurement runs. No image, frame or performance claim comes from them.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-19.md`
- `docs/evidence/2026-12-02/2026-12-02-loader-live-22.md`
- `victory-gpu/src/port.rs:4-24` (routine, 174 MB buffer, 17 MB a frame)
- `victory-gpu/src/copystat.rs:186-188`, `:283-289`, `:1423-1435`
- `victory-gpu/src/shadow.rs:4005-4076`
- `public-v082/docs/riptide-journal.md:222-240`, `:237-240`, `:355-376`, `:412-414`
- `docs/plans/N3-resource-policy.md`
