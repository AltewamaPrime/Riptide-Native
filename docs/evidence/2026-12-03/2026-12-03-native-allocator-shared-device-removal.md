# The device removal: one host allocator shared by every list

**Runs 132-153, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the minidumps were
removed and not uploaded.

## What the bisection named

The 4th submit removed the device with `0x887A0005` / reason `0x887A0001`
(`DXGI_ERROR_INVALID_CALL`) while the fence wait was still reading. The
per-submit probe showed `before=S_OK`, `after_execute=0x887A0001`, so the
`ExecuteCommandLists` itself set the removal.

A per-list trace (`RIPTIDE_LIST_TRACE`) showed the 4th submit carried two lists:
the 51-call graphics list and a 6-call list. A diagnosis-only record limit
(`RIPTIDE_LIST_LIMIT`) then bisected the graphics list:

```text
limit 9 (through ClearRenderTargetView)  still removed
limit 8 (clear excluded)                 still removed
limit 6 (heaps + writes only)            still removed
limit 0 (no recorded command at all)     still removed
```

An **empty** list removed the device. The fault was therefore not in any
recorded command. The reset trace then named it:

```text
D3D12-LIST reset state ptr=… allocator=0x…cb10
D3D12-LIST reset state ptr=… allocator=0x…cb10   (a different list)
D3D12-LIST reset state ptr=… allocator=0x…cb10   (a third list)
```

Every console list was created with the **same** host allocator, because the
title passes one console allocator to `CreateCommandListX` for several lists.
The loader's reset reset that shared allocator for each list. Resetting an
allocator while another **closed but not yet executed** list was recorded from
it invalidates that list's commands; executing the invalidated list is an
invalid call and D3D12 removes the device.

The reference does not share the allocator: its `HostList` owns a dedicated
host allocator and always resets that one (`victory-gpu/src/host.rs:7927-7937`).

## The fix

- `create_command_list_x` creates a **dedicated host allocator** per host list
  (`CreateCommandAllocator` with the list's host type) and creates the host list
  with it. The title's allocator is still checked for kind, but is not used by
  the list.
- `list_reset` resets, and resets the list with, that dedicated allocator.
- `list_release` releases it; a failed host-list creation releases it too.

## Result

Run 152 (full list) and run 153 (after removing the diagnosis limit hook):

```text
clear=4  bad_close=0  reset_failed=0  submits=4  presents=2  removed=0  draws=0
D3D12-PRESENT frame=1 … status=0x00000000
D3D12-PRESENT frame=2 … status=0x00000000
```

The empty-list control (limit 0) with the per-list allocator also passes:
`submits=4 presents=2 removed=0`. The second present is accepted and no device
removal is reported through it. A 0-draw present is still not a frame; the
present image is not yet cleared or filled from the title's plane.

## Also kept from this slice

- The PC vtable slot map is pinned by
  `the_pc_list_clear_and_query_slots_are_the_sdk_order` in
  `crates/riptide-loader/src/hle/d3d12_xs.rs`:
  `ClearDepthStencilView=47`, `ClearRenderTargetView=48`, `BeginQuery=52`.
- `wait_for_submit` now treats the `0xffffffffffffffff` sentinel as a removal
  **before** the `completed < value` loop. The old check sat inside the loop,
  so a removed device was reported as a completed submit.
- `ExecuteCommandLists` refuses the same host list twice in one array by name.
- The per-list trace, the per-submit `GetDeviceRemovedReason` line, the clear's
  RTV desc words and the shader-visible heap binding log stay, behind
  `RIPTIDE_LIST_TRACE`.

## Environment gaps (recorded, not worked around)

- The D3D12 debug layer is unavailable (`0x887A002D`, SDK component missing).
- `riptide-render`'s `frame_compare_cli` test invokes `python`, which resolves
  to the Microsoft Store alias here; that test fails for the environment.

## Rules kept

- Only #53 is translated; every refused set is a subset of the run-113 set.
- `+0x3dda76b` is recorded, not chased; the flag-1 write timestamp deviation
  is unchanged.
- Pack key unchanged; #52, the colour twin, placed contents and `#344`
  unchanged.
