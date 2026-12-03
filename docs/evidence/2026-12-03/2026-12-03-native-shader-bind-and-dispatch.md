# Native #53 bind remap and GPU dispatch

**Run:** offline/device vertical slice, 2026-12-03.
**Input:** `%TEMP%\opencode\riptide-psodump-102\40f2f9ed6d702c11.bin`
(run-102 dump; local only, not committed).
**Device:** NVIDIA GeForce RTX 5070 (10de:2f04). No device removal.
No game data in the repository; no crash dump retained or uploaded.

## The remap authority

`HostShader.user_data` is the only source of title-slot → `b0` dword
mapping. `crates/riptide-render/src/roots.rs` walks those declarations:

- `Table` declaration: the title's table byte offset in the bound
  shader-visible heap becomes the `b0` dword.
- `Constants` declaration: the title's root-constants dword becomes the `b0`
  dword.
- Everything else (`Descriptor`, `ImmediateSampler`, `ResourceHeap`,
  `SamplerHeap`, `Other`) fails by name; a mismatched or missing title binding
  fails by name too (`RootMapError::{KindMismatch, MissingTitle,
  DwordOutOfRange, Unsupported, ...}`).

Unit tests pin the algorithm (`cargo test -p riptide-render --lib roots`:
**3 passed**), including the case where the declaration says table and the
title bound constants (named error), and the unexpressible root-descriptor
case.

For #53 the declaration is exactly:

```text
UserData { index: 4, slot: 0, root: Table, dword: 0 }
```

so `b0[4]` is the title's table offset and nothing else. The device test
asserts that declaration before it maps it.

## Dispatch setup

The translated DXIL shows the contract (dxc -dumpbin):

```text
%18 = cbufferLoadLegacy(b0, 1)          ; user-data dword 4 = table address
%20 = (  %18      + 64) >> 5            ; CBV heap index
%27 = (  %18           ) >> 5           ; SRV heap index
%48 = (  %18 + 32      ) >> 5           ; UAV heap index
coord = cbuffer[0/1] * (x + 0.5, y + 0.5)
sampleLevel(srv, sampler, coord, groupId.z, LOD = cbuffer[2])
textureStore(uav, x, y, groupId.z, sampled)
```

The harness places three descriptors at heap offsets 0/32/64, exactly the
indices above with `b0[4] = 0`:

- SRV: 8x8x1 `R32_FLOAT` `Texture2DArray`, values `x + 8*y + 1`.
- UAV: the same texture, `R32_FLOAT`.
- CBV: 16 bytes `{0.125, 0.125, 0.0, 0.0}` (`1/8`; see below).

The translated root signature is the ADR 0026 contract: `b0` 8 dwords, one
static sampler, both heaps directly indexed, no root descriptors. The title's
table offset maps to `b0[4]`; the shader indexes the same heap.

Command list: upload the source, transition `COPY_DEST → COPY_SOURCE`, copy
it to a source readback (proves the input), transition to
`NON_PIXEL_SHADER_RESOURCE`, bind the heap/root signature/PSO, set `b0` from
`map_user_data`, `Dispatch(1,1,1)`, UAV barrier, transition the UAV to
`COPY_SOURCE`, copy it to a readback, fence, map.

```text
NATIVE-DISPATCH ok hash=40f2f9ed6d702c113c6225093e2dcce7a52830bfaacddb0583d4ce1422ba08b5
  stage=Cs dispatch=1,1,1 texels=64 source=1..64 expected=1..64 readback=1..64
  device_removed=false
```

## Why the CBV is 1/8, not 1.0 (evidence, not a guess)

The first run with a CBV of `{1,1,0,0}` produced:

```text
32.5, 36, 36, ... / 60.5, 64, 64, ...
```

That is exactly what `sampleLevel` yields when texel coordinates `0.5 .. 7.5`
are treated as **normalized** coordinates and clamped at 1.0: `0.5` lands on
the 4.0 texel boundary (bilinear average `32.5`), everything `> 1` clamps to
the last row/column (`36`/`64`). The native sample instruction is
`image_sample_l ... words=[f0900128, 00020000]`; its `unorm` bit (word0 bit
12) is **0**, so the host sample is normalized. The title's CBV therefore
holds the inverse dimensions (`1/8`), not a copy scale. With `0.125` the
coordinates are texel centres and the UAV is the exact copy. The source
readback independently confirms the uploaded texture is `1..64`.

## Boundary

- This proves the translated PSO **dispatches** and writes a known UAV on the
  real device; it does not yet wire the loader's title bind setters.
  `List.SetComputeRootSignature` / `SetComputeRootDescriptorTable` /
  `SetComputeRoot32BitConstant(s)` are still `E_NOTIMPL`, and `prepare` still
  refuses native containers by name.
- #52 stays on the bitcode path; the live run is unchanged (53 PSOs, 151 named
  native refusals, no removal).
- Next: implement those loader setters through `map_user_data`, then wire
  `prepare` and the pack. The 219 are not batched; `+0xf2cc4b` is not chased.
  Open: colour twin for depth-UAV, placed contents until first use, `#344`.
