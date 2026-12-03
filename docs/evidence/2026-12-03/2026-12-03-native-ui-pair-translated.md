# The UI shader pair translates; the pack and the graphics PSO are the walls

**Runs 164-165, 2026-12-03.** The dump is `%TEMP%\opencode\pso86` (outside the
repository; the title's bytes).

## The pair translates through the #53 AOT front end

The stream's 1192-byte VS and 1452-byte PS are **DXBC** (`44 58 42 43`). Through
the same `native_pack` path as #53 (`riptide_shader::emit::translate` +
`verify_with_psv0`):

```text
NATIVE-PACK ok stage=Vs entries=1 key=14f0795b77bc535ee528707e647d4771b85f9c73be0458909b80e738af8dd65a dxil=3532
NATIVE-PACK ok stage=Ps entries=1 key=397807963cd93f5b354cbec91f37f1509bcff6c83c78f902c7d2dacac41e03d3 dxil=3829
```

No graphics instruction was unsupported; no hand-written DXIL was used. The
pack builder now has an `insert` (merge) method and `native_pack --merge`
merged #53 + VS + PS into one 10,559-byte pack (3 entries).

## Two walls remain

**1. The runtime uses another UI permutation.** The runtime probe
(`RIPTIDE_PSO86_TRANSLATE`) sees the same 1192/1452-byte sizes but different
container hashes:

```text
runtime 1192 VS: 33bfc6ec254a900791bbb5cbf944edddd95ad1a09811d11e20d0a32cf6ad8541
runtime 1452 PS: bc7911f9ea8e31fd8ba7aa7bab1725bd9a6c6d226e557009448c2223354a19e9
packed   1192 VS: the 13-vertex.bin pair (its own container hash)
```

The title creates hundreds of UI permutations (the log lists distinct
shader sizes and counts); the single packed pair is not the one the run uses.
The #53 Cs entry does hit (`SHADER-TRANSLATED … stage=Cs`), so the pack lookup
and key path work; the UI pair simply is not the packed variant. Matching one
needs the exact runtime container (captured in the same run) or the set.

**2. The loader has no graphics PSO adapter.** `HostPipelineDevice` is
compute-only: `create_graphics_pipeline` returns `E_NOTIMPL`, the host
`D3D12_GRAPHICS_PIPELINE_STATE_DESC` is not built, and the combined VS/PS root
signature and list bindings are not wired. `native_bind::create_root_signature`
takes one `HostShader`; a graphics PSO needs the union of VS and PS bindings.

No PSO, `SetPipelineState`, draw or readback was fabricated. The 10,241
slot-57 calls and the compute shaders were not batched. #88 stays open.

## What is in place

- `native_pack --merge <out> <existing> <container>...` and
  `PackBuilder::insert`: a pack can carry #53 and the UI pair.
- `PSO86-TRANSLATE` probe at slot 86: proves the runtime pack lookup path.
- The decoded fixed-function state (blend/raster/depth/topology/RT/sample) from
  slot 86's written stream.
- Slots 57 and 86 have named handlers and dumps, both returning `E_NOTIMPL`.

## Next

1. Capture the exact runtime UI pair (same run) and translate it, or translate
   the UI permutation set; add it to the pack.
2. Implement the one graphics PSO: combined VS/PS root signature, host
   `D3D12_GRAPHICS_PIPELINE_STATE_DESC` from the decoded state, RT format 87's
   host mapping (it is `0x57` here; map it or name the stand-in), then register
   the PSO and its bindings.
3. Re-run for `SetPipelineState` + `Draw*`, non-zero RT and PSNR.

## Rules kept

- The pack is unchanged in its #53 entry; the UI entries are additive, keys
  from the same AOT path.
- The slot pin, the per-list allocator fix, the flag-1 write timestamp
  deviation, `#52`, the colour twin, placed contents and `#344` are unchanged.
- `+0x3dda76b` is recorded, not chased.
- Environment gaps: D3D12 debug layer unavailable (`0x887A002D`); `#447` and the
  `frame_compare_cli` python alias remain recorded.
