# The graphics PSO code is in; the pack key still misses

**Runs 166-168, 2026-12-03.** Pack work is under `%TEMP%\opencode` (outside the
repository).

## Wall 2: the graphics PSO adapter

`HostPipelineDevice::create_graphics_pipeline` now builds the host
`D3D12_GRAPHICS_PIPELINE_STATE_DESC` from the `GraphicsPipelineDesc`:

- `pRootSignature`, the VS/PS/DS/HS/GS bytecodes (VS and PS only here);
- blend (336-byte host layout), sample mask, rasterizer, depth-stencil (52-byte
  host layout);
- the input layout (semantic names, semantic index, format, slot, offset,
  class, step);
- IBStripCut 0, topology, NumRenderTargets, RTVFormats[8], DSVFormat,
  SampleDesc, node mask, cached PSO (null), flags.

`native_bind::create_root_signature_many` merges the VS and PS descriptions
(user-data `b0` takes the larger dword count; root descriptors and samplers are
deduplicated by register) and serializes one root signature. `register_pso`
registers the PSO with that root.

**Format 87 is `DXGI_FORMAT_B8G8R8A8_UNORM`** (`pc_format(87) = 87`,
`target_format(87) = 87`; it is not one of the 86/115/67 stand-ins), so no
stand-in is needed.

## Wall 1: the exact pair and the key mismatch

The run's exact 1192/1452 pair is call 13:

```text
VS 33bfc6ec254a900791bbb5cbf944edddd95ad1a09811d11e20d0a32cf6ad8541 (1192)
PS bc7911f9ea8e31fd8ba7aa7bab1725bd9a6c6d226e557009448c2223354a19e9 (1452)
```

`native_pack --merge` on the captured `13-vertex.bin`/`13-pixel.bin` reports
both as **duplicate keys** against the existing pack: the pack already carries
the same containers. Yet the runtime's `prepare_with_state` still returns
`PackMiss` for the 1192/1452 key, and the stream handler logs "not in the
translation pack" for `33bfc6ec`/`bc7911f9`. That is a **key/flags or
translation-fingerprint mismatch** between the pack build and the runtime
lookup, not a missing shader and not a shader instruction.

A root signature was created (`NATIVE-ROOT created … params=1 samplers=1`) in
run 168, but no `D3D12-PSO graphics object=` followed: the VS/PS pair in that
stream did not resolve. `SetPipelineState=0`, `Draw=0`, `presents=2`,
`removed=0`.

## Not done

No PSO object, `SetPipelineState`, draw or readback was fabricated. The
10,241 slot-57 calls and the compute shaders were not batched.

## Next

1. Reconcile the pack key: compare the `native_pack` `PipelineKey` (including
   `native_pack_flags` and `translation_fingerprint`) with the key
   `prepare_with_state` computes at runtime. The merge's duplicate vs the
   runtime miss is the only remaining pack issue.
2. With the pair resolving, `stream_pipeline` creates the graphics PSO; then
   check for `SetPipelineState` + `Draw*`, non-zero RT (format 87) and PSNR.

## Rules kept

- The pack is additive; #53 is unchanged.
- #88 stays open until the draw executes; the slot pin, allocator fix, flag-1
  deviation, `#52`, colour twin, placed contents, `#344`, `#447` and the
  debug-layer gap are unchanged.
- `+0x3dda76b` is recorded, not chased.
