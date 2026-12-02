# 0015: Resources are real host resources; title placement first; no silent copy

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0002 (page table), ADR 0003 (ring heap), ADR 0004 (no copy fallback),
  ADR 0013 (real device), `docs/plans/N3-resource-policy.md`

## Context

Run 18 named the first GPU-memory call: `CreatePlacedResourceX` (device slot 133) at a
title VA, initial state `0xffffffff` (UNDEFINED), before any descriptor heap. This is the
point where the translator's copy/mirror model and the native renderer diverge. The
standing rule is that the first resource gets a policy before it is wrapped.

## Decision

1. **Every resource is a real host `ID3D12Resource`.** Descriptor heaps, upload/readback,
   constants, textures, buffers and (later) swapchain buffers are host objects. No ghost,
   zeroed or inferred resource.
2. **Title placement first.** A resource created at a title VA is placed over the pages
   `riptide-mem` owns; the page table is the source of truth. Aliases are placements, not
   copies.
3. **Real host heaps for the rest.** Descriptor heaps are real host heaps with kind,
   count, flags and nodes preserved, including the shader-visible bit. The title writes
   through the host CPU handle; we copy and rebuild nothing. The increment size is the
   host's number.
4. **Reads may be placed; writes are not (measured).** The translator tried in-place
   host memory and it lost: `VICTORY_PORT_CONSTANTS=1` moved the frame 34.3 -> 37.2 ms,
   the card 46% -> 88-92% busy and fps at 6k+ draws 18.9 -> 7.6 (2.5x worse); the cause
   was the GPU reading the placed 185 MB heap out of host memory over PCIe (latency, not
   bandwidth). `VICTORY_WC_BAR=1` produced flicker and broken faces, and the two-sided
   ring measured a median of 0.00 MB free (max 0.20 MB): not worth building. Therefore:
   - **read-occasionally** data (constants, vertex/index buffers, sampled textures, copy
     sources) may be placed over title memory: the win is no copy;
   - **write-heavy** objects (render targets, depth targets, UAV destinations, anything
     in the swapchain path) are not placed over system memory: every write would stall
     over PCIe. The first resource slice logs the class it assigned from the 56-byte
     description and refuses a write-heavy placement with a named
     `RESOURCE-PLACEMENT write-heavy` failure. It does not silently commit a copy.
5. **Unavailable placement fails by name.** If the host cannot place over the title's
   pages, return `RESOURCE-PLACEMENT <reason>` with the VA, description and caller RVA,
   and count it. Do not silently commit or copy.
6. **A copy is explicit or absent.** A debug stand-in is allowed only with
   `RIPTIDE_DEBUG_RESOURCE_COPY=1`, labelled `DEBUG-COPY`, counted, and never used for
   live/offline evidence or in a measurement. A `Copy*` the title records is the title's
   own copy, counted separately. The path is not implemented in the first-resource
   slice; a placement failure stays a failure even with the switch, with the switch
   logged.

## Wrapping the pages

`OpenExistingHeapFromAddress` (ID3D12Device3) or `OpenExistingHeapFromAddress1`
(ID3D12Device13) wraps the title's committed range as a host heap; `CreatePlacedResource`
then places the host resource at offset 0. The first attempt logs the address alignment
and `MEMORY_BASIC_INFORMATION` (base, allocation base, region size, state, protect,
type) once. If the range is a section view the host refuses, the named failure is the
result. The title VA remains the placement key; `GetGPUVirtualAddress` returns the host
resource's GPU address, which is what shaders and descriptors use.

## Consequences

- The first resource slice must decode the console 56-byte description, map the title VA,
  and create a placed host resource over those pages. If the backend cannot, the named
  failure is the result, not a copy.
- Descriptor heaps are real and uncopied; the translator's per-frame descriptor rebuild
  is not ported, and our descriptor copy count stays zero.
- N4 replay and N5 present build on real resources and real heaps; the ring temporal
  question remains parked (ADR 0003).
- No frame, image or resource content is claimed by this ADR. The policy is
  `docs/plans/N3-resource-policy.md`.

## Run 19: the first resource is write-heavy

Run 19 (`docs/evidence/2026-12-02/2026-12-02-loader-live-19.md`) reached slot 133 with a
174 MiB buffer (`dimension=1`, `width=182452224`, `format=0`, `flags=0x20004`,
`console_layout=1`) at title VA `0x162f0000`, initial layout UNDEFINED. Flags include
`ALLOW_UNORDERED_ACCESS`; the class is **write-heavy**. The named
`RESOURCE-PLACEMENT` failure was returned: no host resource and no copy were created, and
the title asserted at `+0x19f4f58`. That is the policy working on its first concrete
case, not a missing wrapper.

The next backing question is where a write-heavy buffer lives. It is answered in
**ADR 0016**: the buffer is the translator's 174 MB constants/skinning span (the same
routine at `+0x1e86440`; exactly `0xAE00000` bytes), the title **writes** it on the CPU
(`port.rs:20-21`: 17 MB a frame in ~600 pieces), and the `0xae00000` traffic line is an
upload source (`copystat.rs:1426-1435`), not a readback. A pure GPU-local copy without an
upload would drop those writes; a `GPU_UPLOAD` heap cannot alias the title VA; and
in-place placement of this span measured 2.5x worse (`riptide-journal.md:355-372`).
ADR 0016 backs the buffer GPU-local and watches CPU access, so uploads and copy-backs are
counted and demand-driven. CPU reads of GPU-written pages remain unproven; the watch
decides. If neither can be established, the named failure stays.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-18.md`
- `docs/plans/N3-resource-policy.md`
- `victory-gpu/src/device.rs:552` (slot 133 `create_at_address`)
