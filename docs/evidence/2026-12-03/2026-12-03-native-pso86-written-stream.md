# Route 1: the written stream (device slot 86) carries the fixed-function state

**Run 164, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). Descriptions/streams dumped to
`%TEMP%\opencode\pso86` (outside the repository; the title's bytes).

## The title calls the written path

The reference maps **device slot 86 (`0x2b0`)** to `pipeline::create_stream`
(`device.rs:549`), which parses the `StreamDesc { size, stream }` subobject
format that `GraphicsState::read` understands. The title calls slot 86 (it was
1,107 `Device.Unknown` calls in run 160); the loader has now named the handler
and dumps the stream under `RIPTIDE_PSO86_DUMP` (still returning `E_NOTIMPL`).

The stream uses exactly the reference's kinds:

```text
kind 0  16   header
kind 1  24   vertex shader   (Bytecode at +8)
kind 2  24   pixel shader
kind 3/4/5   domain/hull/geometry (null here)
kind 8  336  D3D12_BLEND_DESC
kind 9  8    sample mask
kind 10 48   D3D12_RASTERIZER_DESC
kind 21 64   D3D12_DEPTH_STENCIL_DESC1
kind 17 16   DXGI_SAMPLE_DESC
kind 12 24   D3D12_INPUT_LAYOUT_DESC (+ element array)
kind 14 8    primitive topology type
kind 15 40   D3D12_RT_FORMAT_ARRAY
kind 16 8    depth format
```

The parsed values (call 13, a UI-like `COLOR + POSITION` pipeline):

```text
blend:    A2C=0 indep=0 rt0 enable=1 src=5 dst=6 op=1 srcA=2 dstA=6 opA=1 mask=15
mask:     0xffffffff
raster:   fill=3 (SOLID) cull=1 (NONE) front_ccw=1 depth_clip=1
depth:    enable=0 write=0 func=8 stencil=0
samples:  count=1 quality=0
inputs:   COLOR format 28 offset 0; POSITION format 16 offset 4
topology: 3 (TRIANGLE)
targets:  count=1 format=87
depth format: 0 (UNKNOWN)
```

Call 7 is `POSITION` only (format 16), same blend/raster/topology/target. Call 19
is another `POSITION` variant. These are the title's **written** pipelines.

## What this settles

- The fixed-function fields (blend, raster, depth, sample mask, samples,
  topology, RT formats, depth format) are **recoverable from the title's own
  written stream**; the 388-byte console register block is not needed.
- The reference's `HostPipeline` makes its **own** root signature from the
  translated shaders (`pipeline/host.rs:1-6`); the title's console root-signature
  VA in `w[0]` is not used by the written path. It remains open only for the
  slot-57 preload.
- The loader currently returns `E_NOTIMPL` for slot 86, so the title never gets
  any of these PSOs and never draws.

## The remaining gate

Creating the PSO needs the two shaders translated (the console machine code in
the stream is not host bytecode) and the host graphics-PSO builder:

1. Translate one UI shader pair through the #53 AOT path.
2. Create that one host `D3D12_GRAPHICS_PIPELINE_STATE_DESC` with the decoded
   state and the translated shaders.
3. Re-check for `SetPipelineState` + `Draw*`, non-zero RT pixels and PSNR.

No PSO, `SetPipelineState`, draw or readback was fabricated. The 10,241 slot-57
calls and the compute shaders were not batched. #88 stays open.

## Rules kept

- The pack is unchanged (only #53); a mismatched pack is refused by name.
- The slot pin (draw 12/13/14, clear 47/48), the per-list allocator fix, the
  flag-1 write timestamp deviation, `#52`, the colour twin, placed contents and
  `#344` are unchanged.
- `+0x3dda76b` is recorded, not chased.
- Environment gaps: D3D12 debug layer unavailable (`0x887A002D`); `#447` and the
  `frame_compare_cli` python alias remain recorded.
