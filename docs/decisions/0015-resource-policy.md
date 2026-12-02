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
4. **Unavailable placement fails by name.** If the host cannot place over the title's
   pages, return `RESOURCE-PLACEMENT <reason>` with the VA, description and caller RVA,
   and count it. Do not silently commit or copy.
5. **A copy is explicit or absent.** A debug stand-in is allowed only with
   `RIPTIDE_DEBUG_RESOURCE_COPY=1`, labelled `DEBUG-COPY`, counted, and never used for
   live/offline evidence. A `Copy*` the title records is the title's own copy, counted
   separately.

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

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-18.md`
- `docs/plans/N3-resource-policy.md`
- `victory-gpu/src/device.rs:552` (slot 133 `create_at_address`)
