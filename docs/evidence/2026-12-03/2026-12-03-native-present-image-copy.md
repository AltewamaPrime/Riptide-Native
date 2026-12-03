# The present image: wrapper -> host plane -> back buffer -> readback

**Run 157, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the minidumps were
removed and not uploaded.

## The presented wrapper has host backing

`Queue.PresentX` receives the title's plane resource in the console `PresentX`
layout. That pointer is one of our `ResourceObject` wrappers; its `host` field
is the real device resource. `host_view_resource("PresentX", wrapper)` validates
the wrapper vtable and returns the host pointer. Run 157:

```text
D3D12-PRESENT plane wrapper=0x2a24a0b18f0 host=0x2a22e5fd0a0 dim=3 width=3840 height=2160 format=28 flags=0x300005
D3D12-PRESENT plane wrapper=0x2a24a0b1960 host=0x2a22e5fd9e0 dim=3 width=3840 height=2160 format=28 flags=0x300005
```

Dimension 3 is `D3D12_RESOURCE_DIMENSION_TEXTURE2D`; the plane is a real
3840x2160 `R8G8B8A8_UNORM` texture. The "no host backing" deviation does not
apply.

## The copy and readback

The hidden swapchain is created at the plane's size and format (3840x2160,
format 28; the window stays 256x256 and DXGI scales the present). On each
present, a dedicated copy pipeline records, on its own allocator/list:

```text
back buffer  COMMON/PRESENT -> COPY_DEST
title plane  COMMON         -> COPY_SOURCE
CopyResource(back buffer, title plane)
CopyTextureRegion(plane readback, title plane)   ; still COPY_SOURCE
title plane  COPY_SOURCE    -> COMMON
back buffer  COPY_DEST      -> COPY_SOURCE
CopyTextureRegion(back readback, back buffer)
back buffer  COPY_SOURCE    -> COMMON/PRESENT
```

The two readbacks are READBACK **buffers** (row pitch 15360, 33,177,600 bytes
each); the first attempt used READBACK textures and `CreateCommittedResource`
returned `E_INVALIDARG`, so the buffer + `CopyTextureRegion` path is the one in
use. The fresh command list is closed once after creation; D3D12 refuses to
reset an allocator while a list holds it, which was `E_FAIL` on the first
attempt.

After the copy the title's plane is no longer in `RENDER_TARGET`, so the clear's
tracked state (`rtv_states`) is dropped and the next clear emits its own
barrier.

## Result

Run 157:

```text
D3D12-PRESENT image width=3840 height=2160 bytes=33177600 nonzero=0 equal=true psnr_db=inf hash=0x7f2c361deb0f2325 plane_hash=0x7f2c361deb0f2325
D3D12-PRESENT frame=1 index=0 … status=0x00000000
D3D12-PRESENT accepted presents=1
D3D12-PRESENT image width=3840 height=2160 bytes=33177600 nonzero=0 equal=true psnr_db=inf hash=0x7f2c361deb0f2325 plane_hash=0x7f2c361deb0f2325
D3D12-PRESENT frame=2 index=1 … status=0x00000000
D3D12-PRESENT accepted presents=2
```

**Named content observation:** the image is all zeros because the title's plane
is the render target it clears to `[0,0,0,0]`, and the title records **0 draws**.
The copy is real (33,177,600 bytes, byte-equal to the plane, PSNR infinite) but
the current plane carries no non-zero pixels. A non-zero presented image needs
a draw; that is the next slice, not a fabrication here. No device removal
through the second present.

## Also kept

- The shared-host-allocator root cause and the per-list host allocator fix
  (`docs/evidence/2026-12-03/2026-12-03-native-allocator-shared-device-removal.md`).
- The PC slot map pin test and the fence MAX-sentinel wait guard.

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
