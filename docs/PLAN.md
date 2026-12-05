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
- **No copy-based fallback (ADR 0004).** Placement is core. A copy path may exist only
  as a temporary, clearly labelled debugging mode, off by default, and it must never
  be the design, the default, or the thing that makes a milestone pass.
- **Low memory is a design input, not N6 (ADR 0007).** N1/N2 carry a `LowMemory`
  profile with hard caps; the 12 GB default and the 8 GB profile are the same code.
  A real 8 GB/non-ReBAR card is required before claiming 8 GB performance; a capped
  12 GB card is only a proxy.
- **Vulkan is not the plan (ADR 0007).** D3D12 owns the descriptors; switch only on a
  measured ≥5 ms CPU win at parity or a required feature gap.
- **No game material in the repo.** Evidence is logs, counts, hashes and our own
  test images. Title memory, extracted assets and frame captures stay outside.

## N0 - Boot the user-supplied title with our loader

**Question.** Can we map and start the Xbox Series executable and its DLLs in-process
on Windows, bind every import to our runtime or a named stub, run TLS and the entry
point, and reach a stable first present without the translator's graphics layer?

**Acceptance.**
- `cargo run -p riptide-loader --example run -- --exe <user path> --cache <dir outside the repo>`
  maps the image and its sibling DLLs, logs the module base, section count, TLS callback
  count, import counts (HLE/host/title/missing), and the entry point.
  `tools/run-bounded.ps1 -Exe <user path> -Cache <dir outside the repo>` is the canonical
  bounded launch.
- The process survives 60 s past entry without an unhandled fault, or stops at a
  documented, reproducible missing import.
- No D3D12 call reaches the host through the translator's victory-gpu layer; the boot log
  names the runtime object that received the first graphics call.

**Evidence.** Boot log with the counts and the first-call trace; crash report if any;
local (not committed) screenshot path if a frame appears.

**Dependencies.** None. Reuses the loader/PE/HLE machinery from the Riptide lineage
(see ADR 0001).

## N1 - Native continuing page allocator

**Question.** Can we own title memory - the `XMem*` allocation ABI, its 64 KiB pages,
placeholders, continued runs and aliases, plus the directory shaders use to read raw
40-bit addresses - so a title address resolves to storage we control, without the
translator's copy model?

**Context.** The title's x86-64 runs in our process, so guest VA is process VA; there
is no address translation to port. The translator's `memory.rs` is a mirror/cache, not
a guest allocator, and no continuing page allocator exists in the reference tree
(`docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md:65-70`,
`:148-160`).

**Acceptance.**
- The XMem ABI subset the title imports is implemented: `XMemAlloc/Free`,
  `XMemAllocate/FreePhysicalPages`, `XMemMapPhysicalPages[Scatter]`,
  `XMemVirtualAlloc/Query`, with the title's own `__XMemAllocationHooks__` honored;
  32-bit requests stay below 4 GiB, ordinary memory below the 40-bit ceiling, 2 MiB
  alignment when asked.
- 64 KiB pages with 4 KiB page numbers, placeholder reservation and lazy commit, runs
  of physically continued pages, and aliasing at another address.
- A device-free shader-visible directory resolves `address -> (backing, offset)` for
  the captured page set.
- For every one of the 36,025 page-directory entries in the 2026-12-02 dump, the
  offline decoder returns the same `(arena, offset)` as `pages.txt` (done).
- Property tests: no two live pages alias unless explicitly mapped; continuing an
  allocation preserves every byte; decommit then recommit returns zeroed storage.
- A `LowMemory` profile with hard caps for physical pages, virtual aliases and the
  shader directory; the default 12 GB and 8 GB profiles are the same code (ADR 0007).

**Evidence.** Test log; the 36,025/36,025 comparison
(`docs/evidence/2026-12-02/2026-12-02-page-directory-verify.md`); a state report for a
synthetic 40-bit layout; the import census that names every `XMem*` entry point the
title actually uses.

**Dependencies.** Can start offline from the dump; integrates with N0 for the live
path.

## N2 - Native ring heap placement

**Question.** Can we place the title's ring heap (the memory its submissions and
command buffers live in) at the addresses and with the lifetimes the title expects,
so the GPU reads what the title wrote without a mirror?

**Context.** ADR 0003 now has the XMem trace. The ring is the 2,259.1 MiB virtual run at
`0xe1fe00000`, mapped by 36,146 single-page calls at frame 89 over 6,345 physical
pages (396.6 MiB) with 29,801 aliases; the 185 MB reservation at `0x1e7a0000` is a
separate boot heap, not the ring. No physical frees appear. ADR 0004 makes N2 core:
**no copy-based fallback**, only a temporary, off-by-default debugging mode. The A/B/C
snapshots are optional and only for temporal content.

**Acceptance.**
- The translator XMem trace replays through our runtime and reproduces the boot
  sequence (`D3D12ConfigureVirtualMemoryX` with `page_table_pages: 4`; 15 frame-0
  `XMemVirtualAlloc`; 3 physical allocations; 6 boot maps; 1 boot scatter; 7
  `XMemAlloc`; 4 `VirtualFree`) and the frame-89 ring placement: the
  `0xe1fe00000..0xead110000` virtual set, 36,146 single-page maps **in trace order**,
  6,345 physical pages `1,048,576..1,150,080`, 29,801 aliases, and the same mapping
  states.
- The 909 scatter calls are handled separately (1 boot, 908 world; 75,822 non-zero
  entries, 40,793 zero/unmap entries).
- **No translator-side copy** is on the path; a copy mode cannot make the test pass.
- The runtime's own trace for the same session matches the call sequence as a
  cross-check.
- The contract states whether the object is a temporal ring or a static aliased pool;
  temporal ring requires a read/write trace, not an inference from the map order.
- The live path places the ring without a translator-side copy.

**Evidence.** `docs/evidence/2026-12-02/2026-12-02-xmem-trace-analysis.md`; the replay
log with addresses and mapping states; the contract section in
`docs/ARCHITECTURE.md`. Snapshots are optional.

**Dependencies.** N1; the captured trace (done); N0 is still first.

## N3 - AOT 3D shader + PSO pack

**Question.** Can every 3D shader and pipeline state the title uses in a captured
frame be compiled ahead of time into a content-addressed pack, so the live path
compiles nothing?

**Context.** The translator already translates and caches shaders and builds a host
`D3D12PipelineLibrary`, but the library is adapter/driver-bound, about 1.3 GB, and
some pipelines bypass it; shader coverage is VS/PS/CS/MS only, with HS/DS/GS refused
(`docs/evidence/2026-12-02/2026-12-02-translator-shader-compile.md`). N3 reuses the
front end and DXIL emit; the pack, its key and its coverage report are new.

**Acceptance.**
- Build a pack (`.hsh`) from a capture or a shader/pipeline census: every pipeline in
  the frame either resolves from the pack or appears in a documented miss list with a
  reason.
- A coverage report per stage; every HS/DS/GS/amplification pipeline is either proven
  unused by the title or listed with the work needed.
- The pack is deterministic: two builds from the same inputs have the same root hash.
- A bit-exact per-shader-class test (GPU wave/ray against the reference) passes; a
  class that cannot be made bit-exact is a miss, not a pass. Dual-mode Wave64/Wave32
  only if a measured need exists (ADR 0007).
- A D3D12PipelineLibrary is produced and loads on the target driver; a refused blob
  falls back to explicit compilation and is counted.
- Pack size and load time are reported.

**Evidence.** Manifest with per-pipeline hashes; hit/miss counts; two-build hash
comparison; load log; stage coverage table.

**Dependencies.** N0; a capture or census that exposes the title's shader containers
and pipeline state.

## N4 - Offline native PC DX12 3D renderer: zero-error replay

**Question.** Can a captured frame's command stream run through our own D3D12
renderer with zero errors and a matching image, including ExecuteIndirect, mesh
shaders, UAVs and Xbox texture detiling?

**Context.** The translator's replay records the *post-translation* host D3D12 calls,
not the title's console stream (`docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md:14-38`).
Its frame model, memory snapshot and player are references; N4's frame source is our
runtime's own IR, and **N4 must not depend on translator replay**: issue #25 replay
work stays translator-only, because anything rebuilt from it inherits the translator's
decisions. Its replay never calls the detiler, because `contents.bin` is already
host-layout (`:220-222`), so detiling needs an explicit test.

**Acceptance.**
- Three replays of one captured frame with the D3D12 debug layer on: zero errors,
  zero warnings that indicate a missing resource, PSO or barrier.
- Every draw/dispatch resolves a PSO from the N3 pack; misses are zero or listed.
- The presented image matches the reference within a stated tolerance (hash for exact
  passes, SSIM/PSNR for the rest), with the comparison command in the log.
- Detiling is exercised on at least one known Xbox texture layout and verified against
  a reference decode; a byte-perfect replay alone does not satisfy this.
- `ExecuteIndirect` arguments and mesh-shader/UAV paths are exercised on a frame that
  uses them, or the frame is labelled as not covering them.
- The frame runs under the `LowMemory` cap profile and the memory report names the
  profile; a real 8 GB/non-ReBAR run is required before an 8 GB performance claim
  (ADR 0007).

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
- An 8 GB/non-ReBAR profile is available and tested on real hardware, or explicitly
  labelled UNVERIFIED with a capped-card proxy (ADR 0007).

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
