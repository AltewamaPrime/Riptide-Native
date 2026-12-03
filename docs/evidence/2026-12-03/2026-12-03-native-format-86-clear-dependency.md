# The format-86 target hosts as 28, but the title depends on its optimized clear

**Runs 189-192, 2026-12-03; clean state restored to `a1d3e20` (run 188).**

## The format-86 target hosts when its console clear is omitted

The format-86 render target at `0xdaf7f0000` (1024×4096, flags `0xc00001`)
hosts as the named `86 → 28` colour stand-in when the console clear value is
omitted:

```text
D3D12-RESOURCE request va=0xdaf7f0000 dimension=3 width=1024 height=4096 format=86 flags=0xc00001
D3D12-RESOURCE flags 0xc00001 -> host 0x1 (console-only bits dropped)
D3D12-RESOURCE format 86 -> host 28 (console stand-in)
D3D12-RESOURCE backing va=0xdaf7f0000 … host=0x207c6626670 size=0x1000000
```

The host format 28 mapping stays. The console clear value is omitted for the
stand-in (no optimized clear value on the host resource); the clear value is
not converted.

The format-86 RTV/SRV do have a host view: the unit test
`a_format_86_target_view_carries_the_stand_in` pins the RTV description to 28
and passes with the view hosted. A broad skip of all 86 views was wrong (it
failed that test and skipped 2,308 views). The UAV does not: the host resource
has `ALLOW_RENDER_TARGET` (0x1) but no `ALLOW_UNORDERED_ACCESS`, so the
target-stand-in UAV is a null descriptor and is counted.

## The title reads the target without clearing it

The run order at the removal:

```text
82467  D3D12-RESOURCE request va=0xdaf7f0000 … format=86 flags=0xc00001
82476  D3D12-RESOURCE backing va=0xdaf7f0000 … host=0x207c6626670
82477  D3D12-VIEW host fp=… slot=18 (CreateShaderResourceView)
82478  D3D12-LIST topology console=17 -> host=4
82479  D3D12: Removing Device.
```

There is **no `ClearRenderTargetView` for `0xdaf7f0000`** anywhere in the run.
The title creates the target, reads it through an SRV and dispatches the list
that names it, so it **depends on the optimized clear** that the host stand-in
omits. The dependent work still removes the device
(`0x887A0005`, reason `0x887A0001`): the broad 86-view skip advanced to 80
presents and removed at 81; the UAV-only skip removed at 62; the normal
SRV/RTV host removed at 62. The clean depth-only state has no removal.

## Restored state

`a1d3e20` (the depth-53 fix) is the working tree. Run 188:

```text
presents=63  removed=0  skipped_views=6  skipped_draws=0
Game State: Game Init, Frame 0
```

The title is still Game Init/Frame 0; the format-86 target is the next
resource, and its optimized-clear dependency is the named stop.

## Next gate

The format-86 target needs its clear content on the host before the first read
(the console optimized clear color), without the forbidden clear-value
conversion. Name the dependency and stop here per instruction; do not retry the
clear-value conversion or drop `ALLOW_RENDER_TARGET`.

## Rules kept

- No device removal in the clean depth-53 state; the format-86 dependent work
  is named and the negative device test is recorded.
- Identity, pack/profile, slot pin, allocator fix, flag-1 deviation, `#52`,
  colour twin, placed contents, `#344`, `#447` and the debug-layer gap
  unchanged.
- No draw or readback fabricated; `#88` stays open.
