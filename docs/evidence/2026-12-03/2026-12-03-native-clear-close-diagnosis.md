# `ClearRenderTargetView` close diagnosis: the clear is the rejected command

**Runs 123–130, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the minidumps were
removed and not uploaded.

## The clear path

- Slot 52 maps the title's RTV CPU handle through `view_handle`; the host
  resource is recorded at `CreateRenderTargetView` (`RTV_RESOURCES`) along with
  the host RTV words (`RTV_WORDS`).
- The reference makes a **fresh** host RTV for the clear (`list.rs:1472`); the
  port does too: a host-only 64-slot RTV heap (`D3D12-PRESENT scratch RTV
  heap`) and a fresh `CreateRenderTargetView` from the stored resource/words.
- The resource is transitioned `COMMON(0) → RENDER_TARGET(4)` once, then the
  host `ClearRenderTargetView(clear_handle, color, count, rects)` is recorded.
- `create_committed3` forces the host initial layout to COMMON, as the
  reference does (`layout=0x3 -> host COMMON`).
- Foreign handle, null RTV/color and null/invalid rects fail by name.

## Bisection of the close

The title records a list with `SetDescriptorHeaps` ×2, writes, a wait,
`BarrierGroup` ×2, the clear, then `Close`. The host `Close` returns
**`E_INVALIDARG` (0x80070057)**. Environment-gated diagnostics isolated it
(the diagnostics were removed afterwards; the real path is unchanged):

| Diagnostic | Close | Reset | Verdict |
| --- | --- | --- | --- |
| heaps skipped only | `E_INVALIDARG` | fails | heaps exonerated |
| heaps + clear skipped | `S_OK` | succeeds; 3 submits | clear is the rejected command |
| clear skipped, barrier kept | `S_OK` | succeeds | barrier exonerated |
| fresh RTV + legacy committed | `E_INVALIDARG` | fails | RTV reuse and enhanced resource exonerated |

The allocator (reset first), the PSO/resource presence, the submit wait
(`value=1 completed=1`) and the close/reset logic are all exonerated by the
same trace. **Named reason: a command the host rejects — the
`ClearRenderTargetView` itself** (its RTV/resource/argument validation), not a
barrier state, a missing resource or PSO, an allocator state, or the list
close/reset.

The exact D3D12 validation message is not exposed: the debug layer is
unavailable here (`0x887A002D`), and the fresh-RTV and legacy-committed
reference paths did not change the result. We do not bypass it.

## The wall

Run 130 (real path):

```text
D3D12-PRESENT scratch RTV heap=0x… start=0x… stride=32 count=64
D3D12-LIST ClearRenderTargetView handle=0x… host_handle=0x… clear_handle=0x… resource=0x… color=[0.000,0.000,0.000,0.000] rects=0
D3D12-LIST close ptr=0x… kind=0 (DIRECT) hr=0x80070057
BREAKPOINT rip=… game_scarlett_master.exe+0x5707b8c
```

The title's own `Close` of the clear list fails, so the list stays open
(`closed=0`); `ResetX` then fails (`+0x2474ce1` in runs 115–129) or the title
takes its error path (`+0x5707b8c` in run 130). The clear is recorded but never
submitted, so it does not reach the GPU. The first present remains the blank
swapchain; the present-image readback is not done.

The console allows resetting an open list; the host requires a valid `Close`.
That is the deviation, with removal condition: **the clear command must be
accepted by the host** (the D3D12 validation named, or a valid RTV/resource);
then the real `Close`/`Reset` path works. No force-close, skip, or fake submit
is used.

## Native count 643 -> 581 -> smaller

Every run's unique `SHADER-PREPARE native` set remains a strict subset of run
113's 642: run 114 580 (only-in-113 62, only-in-114 0); runs 115–120 132..174;
run 130 41. It is a path branch: each earlier wall truncates the later
shader-prep branch. Not a counter change.

## Rules kept

- Only #53 is translated; every refused set is a subset of the run-113 set.
- `+0x3dda76b` recorded, not chased; the new `+0x5707b8c` is the title's error
  path after the failed close, named, not chased.
- The flag-1 write timestamp deviation is unchanged.
- Pack key unchanged; #52, the colour twin, placed contents and `#344`
  unchanged.
