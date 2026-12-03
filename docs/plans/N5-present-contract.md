# N5 PresentX / back-buffer contract

Status: contract for #323. Documentation only; no `src/` change.

The reference translator source tree is **not present in this checkout**. The exact
function bodies must be quoted from `public-v082` @ `70fb13b` when that tree is
available. The line references below are the citations already recorded by this
repository; anything not covered by them is marked **UNVERIFIED**, not inferred.

## Translator side

Evidence: `docs/evidence/2026-12-02/2026-12-02-host-submit.md:16-25`,
`docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md:174`
(`host.rs:11725-11749`), and the distance map.

- `public-v082` @ `70fb13b`, GPL-3.0-or-later.
- The translator's queue has a console `PresentX` path distinct from DXGI
  `IDXGISwapChain::Present`; `queue.rs:788-793,1014-1019,1482-1508` are the cited
  argument/return references.
- `PresentX` takes a plane count (`u32`), a plane-array pointer, and a parameters
  pointer; it returns an HRESULT. The pass-through stub in the native loader only
  names those arguments and does not dereference either pointer.
- The live translator present/swapchain reference is `host.rs:11725-11749`: it owns
  the host present path, tearing and Streamline hooks. Replay itself has no swapchain.
- The evidence says the title has **no DXGI swapchain creation**; it presents through
  the console queue slot 32 / `0x100`, not an imported `Present`.

**UNVERIFIED:** the exact packet layout, the translator's swapchain creation order,
its block/non-block behavior, and the precise return codes are not quoted by the
current evidence. Do not invent them from the console ABI.

## Title side

From `docs/evidence/2026-12-02/2026-12-02-distance-map.md` and
`docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`:

- `PresentX` call sites: `0x24824c1` (frame/consumer path) and `0x248b68a` (shutdown
  path; not counted as a present).
- The packet kind is set at `0xcd742f`; plane data is filled at
  `0xcd74c9..0xcd7505`; the consumer routes it through `0x2482261` to `PresentX`.
- Two back buffers are created through device slot 127 (`CreateCommittedResource3`)
  at `game_scarlett_master.exe+0x193e1ba`: `3840x2160`, console format `28`,
  `flags=0x300005`, layout `3`, two committed GPU-local resources. The host QI for
  `ID3D12Device10` succeeds; both calls return `S_OK`; no fallback line.
- Each back buffer receives an SRV, an RTV and a UAV; the first back-buffer SRV is
  byte-equal to a direct host descriptor.
- Pacing uses device slots 78/79/80 (`SetFrameIntervalX`, `ScheduleFrameEventX`,
  `WaitFrameEventX`) on the host clock; `GetFrameStatisticsX` (slot 81) currently
  returns an empty result, not real present statistics.

## Contract

A host implementation must provide:

1. **Back buffers** with the title's requested size/format/flags and stable ownership
   across present. The two slot-127 resources are real host resources; do not replace
   them with a synthetic texture or a foreign swapchain. The exact DXGI swapchain
   creation order is the open question below.
2. **A queue present packet** that accepts `(plane_count, planes, parameters)` and
   returns an HRESULT with the host's real result. It must not return `S_OK` unless a
   present was actually issued. It must not dereference the plane arrays until their
   layout is verified.
3. **Synchronization**: a present must respect the queue's recorded submission and
   fence signal; do not present before the submitted work is complete. The existing
   host-clock pacing remains until the present interval exists; once it lands, origin
   and flip ticks must be tied to the present frame, not the host clock.
4. **Frame statistics**: `GetFrameStatisticsX` may stay empty until a real present
   interval exists; it must not report invented `PresentCount`/`SyncQPCTime`.
5. **Failure modes**: device removed, occluded, out-of-date/present failure and invalid
   packet must be named. A failed present must not update pace/statistics or discard
   the back buffer. A packet with a plane count that does not match the observed
   packet shape must fail before any host call.

## What each wrong answer causes

| wrong answer | consequence |
|---|---|
| blanket `S_OK` from `PresentX` | title believes a frame was presented; no image, pacing/statistics drift; downstream frame-token logic is wrong |
| fake DXGI swapchain | hides the real console present packet and can desynchronize the two slot-127 back buffers |
| present before submit completion | tearing/device-removed races; the next frame reads an incomplete back buffer |
| treat packet planes as arbitrary textures | wrong format/layout, resource-state mismatch, silent corruption |
| invent `GetFrameStatisticsX` values | false pacing/measurement evidence |
| return `S_OK` with no frame token | title's frame cadence and later present timing diverge |

## Open questions for the session

1. What are the `parameters` fields and the packet kind values? The packet builder at
   `0xcd742f` is known, but the field table is not yet named.
2. Are the packet planes the two slot-127 back buffers, copies, or a descriptor/queue
   pair? The current evidence shows the resources and the call edge, not the binding.
3. Does the title wait on a present fence or on `WaitFrameEventX`; what does it do with
   an occluded return?
4. Which exact back-buffer format/flags does the title expect at present time, and does
   it resize?
5. Does the translator's `host.rs` path create a DXGI swapchain or only wrap the title's
   back buffers? The current evidence says the title does not create one, but the
   translator's construction order is not quoted.

The session must answer these with source/disassembly before implementing `PresentX`;
this contract does not make a fake present acceptable.

## References

- `docs/evidence/2026-12-02/2026-12-02-host-submit.md` (Queue slot 32, stub contract)
- `docs/evidence/2026-12-02/2026-12-02-distance-map.md` (call sites, packet, pacing)
- `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md` (slot 127 back buffers)
- `docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md:174` (translator live present)
- `docs/decisions/0014-frame-pacing-host-clock.md`
- `public-v082` @ `70fb13b`, `victory-gpu/src/queue.rs` and `host.rs:11725-11749`,
  GPL-3.0-or-later
