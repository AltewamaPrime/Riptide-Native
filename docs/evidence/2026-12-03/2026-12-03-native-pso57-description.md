# 0x1c8 (device slot 57): the description decoded, and the field that is not

**Run 161, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). The title's descriptions were dumped to
`%TEMP%\opencode\pso57` (outside the repository; the title's bytes).

## The description is the documented one

`RIPTIDE_PSO57_DUMP` on the new slot-57 handler (`create_graphics_pipeline_state_x`,
still returning `E_NOTIMPL`) captured the first 48 calls. Call 01:

```text
w[0] = 0x000001d212b322e0                    root signature (a console VA)
pair0 at 0x0d04d4e614 len 0x184 (388)        console GPU register state
pair1 at 0x0d04d4e798 len 0x0bc (188)        input layout
pair2 at 0x0d49411300 len 0x200 (512)        shader 1 machine code
pair3 at 0x0d04d4e854 len 0x0d0 (208)        shader 1 metadata
pair4 at 0x0d49411500 len 0x200 (512)        shader 2 machine code
pair5 at 0x0d04d4e924 len 0x0b0 (176)        shader 2 metadata
pair6 absent
```

This matches the reference's comment exactly: *the root signature and six
pairs: 388 bytes of the console GPU's register state, an input layout … and
machine code and metadata of two shaders*.

The **input layout decodes**: its semantic names are `POSITION`, `COLOR`,
`TEXCOORD` at 0x54, 0x74, 0x98. The two shader codes start `2e 8d 80 d5 …` and
`df a4 80 d5 …` (console machine code, not DXBC), with metadata at pair3/pair5.

## The field that is not decodable

The 388-byte pair0 is a **console PM4-style register block**, not the
reference's subobject stream:

```text
0000: 08 d8 05 40 04 00 00 00 60 00 10 00 42 00 02 00
0010: a0 16 05 b5 00 00 00 00 00 00 00 00 00 00 00 00
0020: 00 00 00 00 00 00 00 00 1c 01 4c 00 02 00 00 00
```

The reference's `GraphicsState::read` parses **subobjects** with kinds 8 (blend),
10 (rasterizer), 11 (depth-stencil), 12 (input layout), 15 (RT formats); the
block starts with a register-write header (`0x4005d808`, then `0x004c011c`), not
kind 8/10/11. The reference's own `unknown_pipeline` says *What the descriptions
hold is not known*; it dumps the words and pairs and refuses the creation.

So the **blend, rasterizer, depth-stencil/depth-bias, primitive topology type,
render-target formats, sample description and the depth format** are not
decoded. The user's rule is to fail by name rather than guess defaults, so no
host `D3D12_GRAPHICS_PIPELINE_STATE_DESC` was formed and no PSO was created.

A second open field: `w[0]` is `0x1d212b322e0`, a console VA, not a host root
signature pointer; it needs the title's root-signature record mapped to the host
object the loader created.

## What was done, and what was not

- Device slot 57 now has a named handler (`create_graphics_pipeline_state_x`)
  that returns `E_NOTIMPL`; it no longer falls through to `Device.Unknown`.
- It dumps the description under `RIPTIDE_PSO57_DUMP` (first 48 calls) so the
  pairs can be inspected without touching the title.
- **No PSO, no `SetPipelineState`, no draw, no readback** was fabricated.
- The 10,241 slot-57 calls and the compute shaders were not batched.

## Next

1. Recover the console register-state mapping for the 388-byte block (or find a
   title path that creates the same UI pipeline through the written stream
   format, which the reference's `GraphicsState` already parses). Name the
   register fields as they are recovered; do not default them.
2. Map the console root-signature VA in `w[0]` to the host root signature.
3. Translate one UI shader pair through the #53 AOT path, create that one PSO,
   and re-check for `SetPipelineState` + `Draw*`, non-zero RT pixels and PSNR.

## Rules kept

- The pack is unchanged (only #53); a mismatched pack is refused by name.
- #88 stays open until the draw executes.
- The slot pin (draw 12/13/14, clear 47/48), the per-list allocator fix, the
  flag-1 write timestamp deviation, `#52`, the colour twin, placed contents and
  `#344` are unchanged.
- `+0x3dda76b` is recorded, not chased.
- Environment gaps: D3D12 debug layer unavailable (`0x887A002D`); `#447` and the
  `frame_compare_cli` python alias remain recorded.
