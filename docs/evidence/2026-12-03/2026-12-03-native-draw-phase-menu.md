# #88 phase: menu, and the wall is device slot 57 (the UI graphics pipeline)

**Runs 159-160, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the minidumps were
removed and not uploaded.

## The phase is the menu, not a loading clear

The submitted frame records the whole **graphics** state — `IASetIndexBuffer`
(47), `IASetVertexBuffers` (48), `OMSetRenderTargets` (50), graphics root
signature and descriptor tables, viewport/scissor, clear — and the title calls
the **UI graphics pipeline creation** with a POSITION/COLOR/TEXCOORD input
layout. A loading/clear phase would not set index/vertex buffers or a graphics
root signature for a draw; this is the interface's pass waiting on its pipeline.

The 613 `SHADER-PREPARE … E_FAIL` lines are **all compute (`Cs`)** shaders, not
the menu's graphics shaders. They are background compute jobs; the load is not
what fails. The compute path exists (console device slot 62,
`CreateComputePipelineStateX`) and creates 54 compute PSOs (1 translated from
the pack). The graphics/UI path is a different slot and is **not implemented**.

## The wall: device slot 57 (0x1c8)

Every `Device.Unknown` caller was decoded to its device vtable slot (run 160):

```text
slot 57 (0x1c8)  10,241 calls   the UI graphics pipeline
slot 86 (0x2b0)   1,107 calls   unknown console method
slot 67 (0x218)      42 calls   the retried/other pipeline
slot 61 (0x1e8)       8 calls   CreateSamplerX
slot 24 (0xc0)         8 calls   CopyDescriptorsSimple
```

The reference's own `device.rs` calls 57/67 `unknown_pipeline` and documents
0x1c8: *the root signature and six pairs: 388 bytes of the console GPU's
register state, an input layout with semantic names (POSITION, COLOR, TEXCOORD),
and machine code and metadata of two shaders; it is not followed at once (42 of
the first 8,192)*. That is the **UI graphics pipeline**, and the title expects
slot 57 to create it.

The loader's device table leaves slot 57 at `device_missing_unknown`, so the
call returns `E_NOTIMPL`; the title never gets a graphics PSO, never calls
`SetPipelineState`, and never issues a draw. The 0x1c8 creation is called
**10,241 times** in this bounded run, so it is not a one-off miss.

## Why a shader translation alone would not help

The pipeline **creation** is refused before any shader preparation: the console
0x1c8 description (root signature + 388-byte register state + input layout +
two shader machine codes) has to be decoded into a host
`D3D12_GRAPHICS_PIPELINE_STATE_DESC` first. The AOT pack translates the shader
bytes, but it cannot create the PSO on its own. No PSO or draw was fabricated.

## Next (one pipeline, one draw, one readback)

1. Decode the 0x1c8 description (register state, POSITION/COLOR/TEXCOORD input
   layout, two shaders) into the host graphics PSO description, at device slot
   57. The reference's `GraphicsHead`/`GraphicsState` parser is the starting
   point; 0x1c8 is the same class of data in the title's older entry point.
2. Translate one UI shader pair through the same AOT path as #53 and create
   that one host PSO.
3. Re-run and check that a submitted list now contains `SetPipelineState` plus
   a `Draw*`; then read back the RT for non-zero pixels and compare the present
   image by PSNR, with no device removal.

Do not batch the 10,241 slot-57 calls or the compute shaders; one pipeline.

## Rules kept

- The pack is unchanged (only #53); a mismatched pack is refused by name.
- #88 stays open behind the graphics-pipeline wall.
- The slot pin (draw 12/13/14, clear 47/48), the per-list allocator fix, the
  flag-1 write timestamp deviation, `#52`, the colour twin, placed contents and
  `#344` are unchanged.
- `+0x3dda76b` is recorded, not chased.
- Environment gaps: D3D12 debug layer unavailable (`0x887A002D`); `#447` and the
  `frame_compare_cli` python alias remain recorded.
