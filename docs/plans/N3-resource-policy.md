# N3 resource policy

- Status: written before the first GPU-memory resource, 2026-12-02; the write-heavy
  backing is ADR 0016 (accepted, `docs/decisions/0016-write-heavy-backing.md:3`)
- Trigger: live run 18, `CreatePlacedResourceX` (device slot 133)
- Related: ADR 0003 (ring heap), ADR 0004 (no copy fallback), ADR 0013 (real device),
  ADR 0015 (this policy's decision), ADR 0016 (write-heavy backing)

## The first resource

Run 18 (`docs/evidence/2026-12-02/2026-12-02-loader-live-18.md`) named the first
GPU-memory call:

```text
call [r10+0x428]   ; slot 133, CreatePlacedResourceX
                  ; (va, desc, state=0xffffffff UNDEFINED, clear, iid, out)
MISSING-D3D12 Device.CreatePlacedResourceX ... -> E_NOTIMPL
```

The title creates the resource at one of its own 40-bit virtual addresses, before any
descriptor heap. This policy is the boundary that must be decided before that call is
wrapped: what is host memory, what is the title's placement, and what happens when
placement is unavailable.

## The first resource (run 19)

Run 19 reached slot 133 with a **write-heavy** resource:

```text
va=0x162f0000 dimension=1 buffer width=182452224 (174 MiB) format=0
flags=0x20004 (ALLOW_UNORDERED_ACCESS + 0x20000 console) console_layout=1
initial_layout=0xffffffff UNDEFINED
```

The class is `WriteHeavy`; the call returned the named `RESOURCE-PLACEMENT` failure and
no host resource or copy was created. The title asserted at `+0x19f4f58`. This is the
read/write split working: the largest first resource is exactly the kind that must not
be placed over system memory.

The first use is now known, and it is a CPU write. The buffer is the translator's
174 MB constants/skinning span: `port.rs:15-24` says the title's writes are "found and
sent up (17 MB a frame in ~600 pieces)" and that the skinning passes write through the
same view. The `copied from 0x...+0xae00000` traffic line is the upload-source statistic
(`copystat.rs:186-188`, `:1423-1435`), not a readback. CPU reads of GPU-written bytes are
not established; the translator's copy-back is defensive because it has no read hook
(translator journal, `public-v082/docs/riptide-journal.md:222-240`).

The earlier three-way question therefore resolves to:

- **write path:** the title writes the VA directly; a GPU-local resource needs a
  dirty-page upload (no `Map` pointer, so `GPU_UPLOAD` does not remove the copy);
- **read path:** if the title reads a GPU-written page, a copy-back is physically
  required; the page watch counts how much;
- **in-place:** exact but measured 2.5x worse on this span (`riptide-journal.md:355-372`).

ADR 0016 chooses GPU-local with a watched, counted sync. Run 20 is its first slice:
resource creation plus access telemetry; upload and readback land with
`ExecuteCommandLists`. No run 20 until that slice exists.

## Principles

1. **A resource is a real host `ID3D12Resource`.** No ghost object, no zeroed texture,
   no inferred contents. The host object exists before the title receives it.
2. **Title placement comes first.** A resource created at a title VA is placed over the
   title's own pages when the host can do it; the title's CPU address stays the address
   its code writes.
3. **No copy-based fallback as architecture (ADR 0004).** A committed copy is not the
   silent answer to a placement the host refuses.
4. **A failure is named and counted.** Unavailable placement returns an HRESULT and
   logs `RESOURCE-PLACEMENT <reason>`; it does not turn into a different resource.
5. **A copy is never "just getting it booting".** If a debug stand-in exists, it is
   behind an explicit switch, labelled, and counted.

## What is backed by a real host heap

| object | host backing | notes |
|---|---|---|
| Descriptor heaps (CBV/SRV/UAV, sampler, RTV, DSV) | real `ID3D12DescriptorHeap`, kind/count/flags/nodes preserved; shader-visible bit preserved | the title writes through the host CPU handle; no copy, no restride; CPU and GPU handles are the host's (not assumed equal) |
| Upload, readback and staging buffers | real host `D3D12_HEAP_TYPE_UPLOAD` / `READBACK` committed heap; CPU-visible mapping | the title VA aliases the mapped range where the API allows; otherwise the host handle is what the title uses |
| Constant buffers and small CPU-written buffers | same as upload, or a placed range in a CPU-visible host heap | no per-draw rebuild |
| Default/custom GPU textures and buffers the title does not place | real host default/custom heap, committed or placed | the host resource is created from the console description |
| Write-heavy buffers (UAV destinations, render/depth targets) | real host GPU-local committed resource; the title VA is a key | CPU writes are watched and uploaded as dirty pages; CPU reads of GPU-written pages are watched and counted (ADR 0016) |
| Swapchain buffers | real DXGI swapchain buffers (N5) | no fake present; not built yet |

The descriptor heap path has one rule: **we copy nothing and rebuild nothing.** The
title populates its own heap; we return real host handles. The translator's ~9,400
descriptor-table rebuilds per frame and 81 % per-draw cost are not ported.

## What is backed by the title's own placement

For `CreatePlacedResourceX` (slot 133):

- This path is for the read-occasionally class only. Write-heavy resources are GPU-local
  (ADR 0016) and do not use title placement.
- The VA is a 40-bit title address. `riptide-mem` owns the page table and is the source
  of truth (ADR 0002). The 64 KiB page run behind the VA is the placement contract.
- The host resource is created **placed** in a host heap whose backing is the same pages
  (external/shared memory or a host heap backed by the title's pages). The title's CPU
  address and the host resource refer to one allocation, not a copy.
- The page table may alias several resources at one title VA over time (the ring heap is
  the known case: 2,259.1 MiB virtual, 6,345 physical pages, 29,801 aliases). A resource
  is placed for its current alias; a later alias is a new placement, not a copy.
- The ring heap's placed resources use the same rule. The temporal reuse question stays
  parked (ADR 0003) until a read/write trace; it does not change the no-copy rule.
- If the host requires 64 KiB heap alignment or a larger resource alignment, the
  placement offset is derived from the title VA and the host requirement; the mapping is
  recorded.

## Fallback when placement is unavailable

Placement is unavailable when any of these holds:

- the host refuses the resource description (format, dimension, flags, layout),
- the backend cannot back a host heap with the title's pages (no shared/external memory,
  CPU-only pages, unsupported texture sharing),
- the VA range is not committed in `riptide-mem` or is not backed by a host allocation,
- the host requires a layout the console description cannot express.

In that case:

1. Return a named failure: `RESOURCE-PLACEMENT <reason>` with the HRESULT, the title VA,
   the description's dimension/format/flags, and the caller RVA.
2. Count `placement_failures` and `placement_unavailable_bytes`.
3. **Do not create a committed copy in its place.** The title gets the failure, not a
   different resource.

**Debug stand-in only.** With the explicit switch `RIPTIDE_DEBUG_RESOURCE_COPY=1`, a
committed host resource may stand in for an unavailable placement. It is created in a
debug heap, copied explicitly, logged as

```text
DEBUG-COPY resource=<va> bytes=<n> reason=<...>
```

and counted in `debug_copies` / `debug_copy_bytes`. It is never the default, never used
for live or offline evidence, and never described as placement. A run with the switch
off must not contain a `DEBUG-COPY` line.

**Title copies are not ours.** A `CopyResource`/`CopyBufferRegion` the title records is
the title's own copy; it is forwarded with the list and counted as `title_copies`, not
as a fallback. It is not a substitute for placement.

## Descriptors and the increment size

- The increment size is the host's own number. Run 18 observed 32 bytes for
  `CBV_SRV_UAV`; the title uses it for its layout. A console number substituted here
  would surface later as a wrong descriptor stride, a picture bug rather than a crash.
- Descriptor heaps keep kind, count, flags and nodes. A shader-visible heap stays
  shader-visible; mapping it otherwise would fail at bind time as a missing descriptor.
- We do not mirror descriptor writes. The title's writes are its own; our copy count is
  zero by construction. When `SetDescriptorHeaps` lands, count the title's binds and the
  heaps it names; do not rebuild the table.

## Counters and evidence

| counter | meaning |
|---|---|
| `resources_created` | real host resources returned to the title |
| `resources_placed` | placed over the title's pages |
| `resources_committed` | committed host resources the title asked for (not a fallback) |
| `placement_failures` | placement unavailable, named failure |
| `debug_copies` / `debug_copy_bytes` | explicit debug stand-in only; zero in normal runs |
| `title_copies` | `Copy*` calls the title records |
| `descriptor_heaps` / `descriptor_cpu_handles` / `descriptor_gpu_handles` | real heaps and handles handed out; our descriptor copies are zero |
| `resource_cpu_writes` / `resource_cpu_write_pages` | title writes observed by the page watch (ADR 0016) |
| `resource_cpu_reads` / `resource_cpu_read_pages` | title reads observed by the page watch |
| `upload_bytes` / `readback_bytes` | bytes moved to/from the GPU-local host resource, counted by reason |

No frame, image or resource content is claimed until the host resource exists and the
renderer executes. Offline replay (N4) and live present (N5) get their evidence later.

## Open items for the write-heavy slice (ADR 0016)

- Create the GPU-local resource for the write-heavy class and return it with the console
  description and the host GPU address (done in the classifier, not yet for this class).
- Watch the title VA pages for CPU writes and reads. Slice 1 (run 20) logs and counts
  them; upload and readback land after `ExecuteCommandLists` exists, because no GPU work
  consumes the data yet.
- Keep the 56-byte decode and the read/write classifier; the read-occasionally placement
  path stays as written.
- The next calls after the resource are expected to be descriptor heap creation and
  `SetDescriptorHeaps`; count before forwarding, as agreed.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-18.md`
- ADR 0003, ADR 0004, ADR 0015
- `victory-gpu/src/device.rs:552` (`create_at_address`, slot 133)
- `docs/d3d12_xs_console_abi.md` (slot 133 `CreatePlacedResourceX`), if present
