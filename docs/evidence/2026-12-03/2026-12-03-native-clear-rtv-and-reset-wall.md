# Slot 52 `ClearRenderTargetView`, and the open clear list

**Runs 115–120, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the 23.5 MB minidumps
were removed and not uploaded.

## Slot 52 `ClearRenderTargetView`

Reference: `victory-gpu/src/list.rs:1444-1484`. The console ABI is
`(handle, color[4], count, rects)`; the console and host rectangle layouts are
both four i32s.

Implementation (`d3d12_xs.rs`):

- `handle` is the title's RTV CPU handle. `view_handle` maps it to the host
  descriptor heap; `CreateRenderTargetView` records the host resource in
  `RTV_RESOURCES`.
- The host resource is put in `RENDER_TARGET` (4) once from `COMMON` (0) through
  a host `ResourceBarrier`; `RTV_STATES` remembers the state so a repeated clear
  does not emit an invalid transition.
- The host list then records
  `ClearRenderTargetView(host_handle, color, count, rects)`; the list runs it at
  submission.
- A foreign handle, a null RTV, a null color, `count > 0` with null rects, and a
  rect with `right < left` or `bottom < top` fail by name (`E_INVALIDARG`).
- Tests: `a_clear_maps_the_rtv_and_transitions_once`,
  `a_clear_of_a_foreign_handle_is_named`; 217 loader tests, clippy clean.

Run 120:

```text
D3D12-LIST ClearRenderTargetView barrier resource=0x… 0x0 -> 0x4
D3D12-LIST ClearRenderTargetView handle=0x… host_handle=0x… resource=0x… color=[0.000,0.000,0.000,0.000] rects=0
MISSING-D3D12 List.Unknown = 0
```

## Submit wait and reset order

The reference runs the lists and waits (decision 0007). A private host fence per
queue now signs every submit and `GetCompletedValue` is polled (5 s bound):

```text
D3D12-QUEUE submit wait value=1 completed=1
D3D12-QUEUE submit Queue.ExecuteCommandListsX count=1 queue_kind=0 submits=1
```

The list reset resets the host allocator first and then the list, as the
reference does (`host.rs:7933-7937`), and skips resetting a list left open and
empty (`host.rs:7927-7931`). The run-115 `Reset` was `E_INVALIDARG` before the
allocator reset; the run-120 state log shows why it still is.

## The open clear list wall

Run 120's reset state log for the clear list (`ptr=0x…`):

```text
D3D12-LIST reset state ptr=… calls=2  reset_calls=0 closed=1 kind=0   (before the clear)
D3D12-LIST reset state ptr=… calls=14 reset_calls=2 closed=0 kind=0   (after the clear)
D3D12-LIST reset failed kind=0 hr=0x80070057
BREAKPOINT rip=… game_scarlett_master.exe+0x2474ce1
```

The title records the clear into a list it **never closes** (`closed=0`, 12
calls since the reset), submits a **different** closed list, and then calls
`ResetX` (console list slot 139; the helper at `+0x2474cc0` does
`call [rax+0x458]`) which falls into `int3` at `+0x2474ce1` when the host
`Reset` returns a negative HRESULT. The host `Reset` is `E_INVALIDARG`
(`0x80070057`) because the list is open; a host `Close` on that same open list
returns `E_FAIL` (`0x80004005`, run 116). The clear is **recorded** but never
submitted, so it does not reach the GPU.

This is the new wall: the open clear list cannot be closed or reset. It is named
and not widened. The next slice starts with that list — find the recorded
command/state that makes the host `Close` fail (the clear's RTV descriptor, the
`COMMON -> RENDER_TARGET` transition, or an unimplemented list command) or the
title's close path for the clear list.

## Native count 643 -> 581

The count is the per-run set of unique `SHADER-PREPARE native` blake3 values.
Every run's set is a **strict subset** of run 113's 642:

```text
run 113 642  + #53 = 643   (4 submits, 2 presents)
run 114 580  + #53 = 581   (4 submits, 2 presents; only-in-113 62, only-in-114 0)
run 115 141  run 116 132  run 117 149  run 118 174  run 119 153  run 120 171
                     (all subsets of 114 and 113; 1 submit, 1 present)
```

643 -> 581 is the slot-52 clear wall: run 114 handles slot 71 (write) and stops
at slot 52 (clear), so the later shader-prep branch that produced the 62
containers only in run 113 is not reached. 581 -> 132..174 is the reset wall:
the run stops even earlier, so fewer containers are reached. It is a **path
branch**, not a counter change; no run contains a container the earlier run did
not.

## Present image

Not done. The first present is still the blank swapchain (real `Present`, no
clear/copy of the title's plane). The clear list is not submitted, so the plane
is not filled by it; the `planes=1 resources=1 resource=0x…` prefix is logged
but not copied. The present-image acceptance (a readback matching the plane) is
not met.

## Rules kept

- Only #53 is translated; every refused set is a subset of the run-113 set.
- `+0x3dda76b` is recorded, not chased; no identity synthesized.
- The flag-1 write timestamp deviation is unchanged.
- Pack key unchanged; #52, the colour twin, placed contents and `#344`
  unchanged.
