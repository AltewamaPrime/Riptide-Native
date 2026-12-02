# Plan

Source of truth for the road. Coarse by design: an ADR carries the detail, an
evidence file carries the proof. A milestone is done only when its evidence exists
and `docs/STATUS.md` points at it.

The map is adapted from the Zettrox/`whiplash-native` milestone list (M0-M6) as
reported by the maintainer. It is orientation, not authority; every claim we rely on
gets verified here.

## Rules that apply to every milestone

- **One question.** A milestone answers one question. If it answers two, split it.
- **Evidence before claim.** Acceptance is a command whose output is saved under
  `docs/evidence/YYYY-MM-DD/`, not a code review.
- **Offline first.** Anything that can be proven from the captured arenas, the
  translator's captures, or synthetic data is proven before the title is launched.
- **One game instance.** The title is launched only when `NEXT.md` says so, with the
  measurement lock held. Never during another session's measurement.
- **No game material in the repo.** Evidence is logs, counts, hashes and our own
  test images. Title memory, extracted assets and frame captures stay outside.

## N0 - Boot the user-supplied title with our loader

**Question.** Can we map and start the Xbox Series executable and its DLLs in-process
on Windows, bind every import to our runtime or a named stub, run TLS and the entry
point, and reach a stable first present without the translator's graphics layer?

**Acceptance.**
- `riptide boot --exe <user path>` maps the image and its sibling DLLs, logs the
  module base, section count, TLS slot, import count, resolved vs stubbed imports, and
  the entry point.
- The process survives 60 s past entry without an unhandled fault, or stops at a
  documented, reproducible missing import.
- No D3D12 call reaches the host through the translator's `victory-gpu`; the boot log
  names the runtime object that received the first graphics call.

**Evidence.** Boot log with the counts and the first-call trace; crash report if any;
local (not committed) screenshot path if a frame appears.

**Dependencies.** None. Reuses the loader/PE/HLE machinery from the Riptide lineage
(see ADR 0001).

## N1 - Native continuing page allocator

**Question.** Can we own the title's 64 KiB page mapping and allocation - including
continuing a physically non-contiguous allocation - so a title address resolves to
storage we control, without the translator's copy model?

**Acceptance.**
- A standalone allocator maps a 40-bit address space, commits/decommits/continues
  64 KiB pages, and resolves `address -> (backing, offset)`.
- For every one of the 36,025 page-directory entries in the 2026-12-02 dump, the
  decoder returns the same `(arena, offset)` as `pages.txt`.
- Property tests: no two live pages alias; continuing an allocation preserves every
  byte; decommit then recommit returns zeroed storage.
- The allocator has no dependency on a live D3D12 device.

**Evidence.** Test log; the 36,025/36,025 comparison; a state report for a synthetic
40-bit layout.

**Dependencies.** Can start offline from the dump; integrates with N0 for the live
path.

## N2 - Native ring heap placement

**Question.** Can we place the title's ring heap (the memory its submissions and
command buffers live in) at the addresses and with the lifetimes the title expects,
so the GPU reads what the title wrote without a mirror?

**Acceptance.**
- A placement trace from a capture is replayed: every allocation resolves to a ring
  segment, every segment has a documented owner and lifetime, and no translator-side
  copy is made.
- A synthetic producer/consumer test wraps the ring exactly as the title does and the
  consumer sees every byte in order.
- The layout is written down (address range, alignment, wrap rule, fences).

**Evidence.** Placement log with addresses/sizes; ring wrap test output; the layout
section added to `docs/ARCHITECTURE.md`.

**Dependencies.** N1.

## N3 - AOT 3D shader + PSO pack

**Question.** Can every 3D shader and pipeline state the title uses in a captured
frame be compiled ahead of time into a content-addressed pack, so the live path
compiles nothing?

**Acceptance.**
- Build a pack (`.hsh`) from a translator capture: every pipeline in the frame either
  resolves from the pack or appears in a documented miss list with a reason.
- The pack is deterministic: two builds from the same inputs have the same root hash.
- A D3D12PipelineLibrary is produced and loads on the target driver; a miss falls back
  to explicit compilation and is counted.
- Pack size and load time are reported.

**Evidence.** Manifest with per-pipeline hashes; hit/miss counts; two-build hash
comparison; load log.

**Dependencies.** N0; a capture produced by the translator (record path).

## N4 - Offline native PC DX12 3D renderer: zero-error replay

**Question.** Can a captured frame's command stream run through our own D3D12
renderer with zero errors and a matching image, including ExecuteIndirect, mesh
shaders, UAVs and Xbox texture detiling?

**Acceptance.**
- Three replays of one captured frame with the D3D12 debug layer on: zero errors,
  zero warnings that indicate a missing resource, PSO or barrier.
- Every draw/dispatch resolves a PSO from the N3 pack; misses are zero or listed.
- The presented image matches the reference within a stated tolerance (hash for exact
  passes, SSIM/PSNR for the rest), with the comparison command in the log.
- Detiling is exercised on at least one known Xbox texture layout and verified against
  a reference decode.

**Evidence.** Replay log, debug-layer output, image comparison, PIX/RGP capture if
available, detiling test.

**Dependencies.** N1, N2, N3.

## N5 - Live native swapchain into a running game

**Question.** Can the running title present through our renderer, with no translator
in the path, at a stable frame rate?

**Acceptance.**
- The title reaches gameplay and presents through our swapchain for 10 minutes
  without a device removal or unhandled fault.
- Frame time and fps are logged with the standard route/time-of-day note; p50 and p10
  reported.
- The log proves no call reached the translator's host-D3D12 path.

**Evidence.** Live log, frame-time distribution, local screenshot path, device-removal
watch.

**Dependencies.** N4.

## N6 - Polish

**Question.** Can we hit the target on a 12 GB card at 1440p internal: 30-40 fps in the
world, under the 8 GB mip cap, with no unexplained visual regressions and a working
graphics settings UI?

**Acceptance.**
- Median 30-40 fps in the world at 1440p internal with ray tracing on, measured over a
  documented route, with p10 reported.
- Mip memory under 8 GB; no black textures under pressure.
- A visual regression list exists, each item with a screenshot pair and an owner.
- Graphics settings persist and change the expected knobs.

**Evidence.** Measurement log with the exact route and build hash; memory report;
visual comparison index; settings test.

**Dependencies.** N5.

## Out of scope

- A kernel driver, a Vulkan port, or a DRM circumvention feature. See
  `docs/decisions/0001-reuse-or-rewrite.md`.
- Redesigning the title's rendering algorithm; the native path must reproduce the
  title's output, not improve it.
- Shipping game data or a launcher that distributes it.

## Milestone discipline

`NEXT.md` names the current milestone and the one next action. A milestone does not
start until the previous one's evidence is in `docs/STATUS.md`, unless the next one is
explicitly offline and independent (N1 may start from the dump while N0 waits for a
game session). When a milestone is abandoned, the journal records the number that
killed it.
