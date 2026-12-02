# 0014: Frame pacing is a host clock until the swapchain exists

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0007 (D3D12), ADR 0013 (real device), run 17

## Context

Run 16 reached the console frame-pacing calls after the command-list warm-up:
`SetFrameIntervalX` (device slot 78) and `ScheduleFrameEventX` (slot 79), then asserted.
There is no swapchain or `PresentX` yet, so there is no host present interval to pace
against. The title needs a clock, not a fabricated GPU fence: the console events are
timing, and a wrong timing source shows up as a stalled or spinning loop.

## Decision

Frame pacing is a host clock owned by the device, not a GPU object:

- `SetFrameIntervalX(length_us, period, flags)` sets the interval: `0` means 60 Hz
  (16,667 us), otherwise `length_us`. The clock starts now; ticks are absolute
  (`start + n * interval`), so lateness does not accumulate.
- `ScheduleFrameEventX(kind, offset_us, list, flags)` records the event's offset for its
  kind and returns `S_OK`. The observed offset is zero; a non-zero offset is a host delay
  on the next tick, not a GPU fence. Console-only kinds beyond origin/vblank/flip get
  their own tick slot and are named in the log.
- `WaitFrameEventX(kind, timeout_ms, list, flags, token)` sleeps to the next tick for
  that kind or to the timeout (`S_FALSE`). An origin wait (kind 0) increments the frame
  counter and writes the frame number to `token`; the token-on-timeout flag also counts
  a frame. Each kind has its own last-tick, so two waits for the same kind do not end on
  the same tick.
- `GetFrameStatisticsX` returns count 0: the host keeps no console statistics. It is
  named as console-only in the log.

**No swapchain yet.** When `PresentX` lands, the origin/flip ticks are tied to the
swapchain's present interval and the frame token is the present frame. Until then the
clock is the timer; no GPU fence or presented frame is claimed.

## Consequences

- Run 17 set a 33,333 us interval and scheduled origin and flip; the first wait comes
  after the descriptor query that now blocks the title.
- The list stream's `lists_per_frame` becomes real when the first origin wait runs; the
  loading phase's 581 lists remain a warm-up count, not a per-frame count.
- The console event offsets and statistics are decoded and logged, not passed to a host
  API that has no equivalent.
- No frame, present or swapchain resource is fabricated; this ADR does not claim a
  displayed frame.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-17.md`
- `crates/riptide-loader/src/hle/d3d12_xs.rs`
- `victory-gpu/src/frame.rs:92-138, 181-235, 326-338`
