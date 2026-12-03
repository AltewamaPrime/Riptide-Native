# `ClearRenderTargetView`: the vtable slot, the readback, and the device removal

**Runs 123-131, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the minidumps were
removed and not uploaded.

## Root cause: the clear was called at the wrong PC vtable slot

The loader's `pc::list::CLEAR_RENDER_TARGET_VIEW` was **52**. The live
`ID3D12GraphicsCommandList` vtable (read through the `windows` crate's
`Interface::vtable` on the real device) has:

```text
ClearDepthStencilView = slot 47
ClearRenderTargetView = slot 48
raw slot 51 = 0x…6650   raw slot 52 = 0x…9960   wrapper clear = 0x…9130
```

Slot 52 is `BeginQuery`, not `ClearRenderTargetView`. The loader was recording
a `BeginQuery` with clear arguments; the host rejected the command, so the
list `Close` returned `E_INVALIDARG` and the reset/error path followed. This is
the named validation: **the vtable slot**, not the barrier, heaps, allocator,
PSO/resource presence, resource flags, view format, array or rects.

Fix: `pc::list::CLEAR_RENDER_TARGET_VIEW = 48`; the loader unit test's fake
host slot is 48.

## Minimal host experiment

The experiment builds a **committed 3840x2160 `R8G8B8A8_UNORM`** resource, an
RTV in a host RTV heap, transitions `COMMON -> RENDER_TARGET`, clears
`[0,0,0,0]`, closes, executes, copies to a readback buffer and checks the
pixels. The known-good `windows`-crate clear passes; the raw slot-52 call
fails. With slot 48:

```text
rt-only (flags 0x1):        close=0x0  readback RGBA=[0,0,0,0] exact
rt+uav  (flags 0x5, title): close=0x0  readback RGBA=[0,0,0,0] exact
typeless view:              close=0x0  readback [0,0,0,0]; device removes at execution
array2-2darray:             device removes before the next queue (not the title's array 1)
```

The title's exact configuration is the `rt+uav` row: **it passes and reads back
the clear colour exactly**. The typeless view is invalid only at execution, so
the view must be concrete (the title's is 28, concrete); the array variation is
not the title's shape (array 1).

## Run 131

```text
clear=3  bad_close=0  reset_failed=0  submits=4  presents=1
```

The clear lists now close, reset and submit; the clears at the title's render
targets execute. The first present is accepted. The new wall is a **device
removal**:

```text
FENCE-ORACLE … removed=true
D3D12-PRESENT frame=2 … failed: Present failed (0x887a0005); device removal reason: 0x887a0001
BREAKPOINT … game_scarlett_master.exe+0x2474606
```

`0x887A0001` is `DXGI_ERROR_INVALID_CALL`, not a hang or driver crash. The title
hits its error helper at `+0x2474606`. The present-image copy is therefore not
done; the next slice is the invalid host call that removes the device after the
clear.

## Native count

Every run's unique `SHADER-PREPARE native` set remains a strict subset of run
113's 642 (114 580; 115-120 132..174; 130 41). It is a path branch, not a
counter change.

## Rules kept

- Only #53 is translated; every refused set is a subset of the run-113 set.
- `+0x3dda76b` recorded, not chased; `+0x2474606` is the device-removal error
  path, named, not chased.
- The flag-1 write timestamp deviation is unchanged.
- Pack key unchanged; #52, the colour twin, placed contents and `#344`
  unchanged.
