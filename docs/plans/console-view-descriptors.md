# Console view-descriptor widths and fields

Derived from `crates/riptide-loader/src/hle/d3d12_xs.rs` (`host_view_width` /
`console_view_width`) and the PC D3D12 unions. `console_view_width` equals the host
width for every shape in this table: the console SRV record has the same padding word
as `D3D12_SHADER_RESOURCE_VIEW_DESC`; RTV/DSV/UAV have no such pad.

Word 0 is `Format`, word 1 is `ViewDimension`. The union starts at **word 4 (byte
16)** for SRV and **word 2 (byte 8)** for RTV/DSV/UAV. Widths below include the
four-word SRV header or the two-word RTV/DSV/UAV header.

## SRV (`Device.CreateShaderResourceView`)

| dimension | shape | words | union fields (after word 4) | status |
|---|---|---:|---|---|
| 1 | BUFFER | 9 | FirstElement(2), NumElements, StructureByteStride, Flags | observed (run 222) |
| 2 | TEXTURE1D | 7 | MostDetailedMip, MipLevels, ResourceMinLODClamp | code-derived |
| 3 | TEXTURE1DARRAY | 9 | + FirstArraySlice, ArraySize | code-derived |
| 4 | TEXTURE2D | 8 | MostDetailedMip, MipLevels, PlaneSlice, ResourceMinLODClamp | observed (run 222) |
| 5 | TEXTURE2DARRAY | 10 | + FirstArraySlice, ArraySize, PlaneSlice | code-derived |
| 6 | TEXTURE2DMS | 5 | UnusedField_NothingToDefine | code-derived |
| 7 | TEXTURE2DMSARRAY | 6 | FirstArraySlice, ArraySize | code-derived |
| 8 | TEXTURE3D | 7 | MostDetailedMip, MipLevels, ResourceMinLODClamp | code-derived |
| 9 | TEXTURECUBE | 7 | MostDetailedMip, MipLevels, ResourceMinLODClamp | code-derived |
| 10 | TEXTURECUBEARRAY | 9 | + FirstArraySlice, ArraySize | code-derived |
| 11 | RAYTRACING_ACCELERATION_STRUCTURE | 5 | GPUVA(2 expected) | **dead**: no console record found |

The RTAS row is retired as **dead**, not unresolved. The loader copies 5 words,
while `D3D12_RAYTRACING_ACCELERATION_STRUCTURE_SRV` holds a 64-bit `Location` and
the PC union would make the description 6 words; that 6-word map is only the PC
structure, not a console record. No dimension-11 console SRV record was found in
the available reference snapshots, the descriptor-research refs, or the available
replay capture (the recorder nulls RTAS views), so no width is pinned and the
loader is left at 5 rather than guessed. The pinned `public-v082 @ 70fb13b`
tree was not present on the search host; see
`docs/evidence/2026-12-04/2026-12-04-rtas-srv-width.md` for every searched source.

## UAV (`Device.CreateUnorderedAccessView`)

| dimension | shape | words | union fields (after word 2) | status |
|---|---|---:|---|---|
| 1 | BUFFER | 9 | FirstElement(2), NumElements, StructureByteStride, CounterOffset(2), Flags | observed (run 224) |
| 2 | TEXTURE1D | 3 | MipSlice | code-derived |
| 3 | TEXTURE1DARRAY | 5 | MipSlice, FirstArraySlice, ArraySize | code-derived |
| 4 | TEXTURE2D | 4 | MipSlice, PlaneSlice | code-derived |
| 5 | TEXTURE2DARRAY | 6 | MipSlice, FirstArraySlice, ArraySize, PlaneSlice | code-derived |
| 8 | TEXTURE3D | 5 | MipSlice, FirstWSlice, WSize | code-derived |

UAV has no MSAA variants and no component-mapping word. Dimensions 6/7/9/10 fall
through to the 6-word default in the loader; no console record exists for them.

## RTV (`Device.CreateRenderTargetView`)

| dimension | shape | words | union fields (after word 2) | status |
|---|---|---:|---|---|
| 1 | BUFFER | 4 | FirstElement, NumElements | code-derived |
| 2 | TEXTURE1D | 3 | MipSlice | code-derived |
| 3 | TEXTURE1DARRAY | 5 | MipSlice, FirstArraySlice, ArraySize | code-derived |
| 4 | TEXTURE2D | 4 | MipSlice, PlaneSlice | code-derived |
| 5 | TEXTURE2DARRAY | 6 | MipSlice, FirstArraySlice, ArraySize, PlaneSlice | code-derived |
| 6 | TEXTURE2DMS | 3 | UnusedField_NothingToDefine | code-derived |
| 7 | TEXTURE2DMSARRAY | 4 | FirstArraySlice, ArraySize | code-derived |
| 8 | TEXTURE3D | 5 | MipSlice, FirstWSlice, WSize | code-derived |

## DSV (`Device.CreateDepthStencilView`)

| dimension | shape | words | union fields (after word 2) | status |
|---|---|---:|---|---|
| 1 | TEXTURE1D | 3 | MipSlice | code-derived |
| 2 | TEXTURE1DARRAY | 5 | MipSlice, FirstArraySlice, ArraySize | code-derived |
| 3 | TEXTURE2D | 3 | MipSlice | code-derived |
| 4 | TEXTURE2DARRAY | 5 | MipSlice, FirstArraySlice, ArraySize | code-derived |
| 5 | TEXTURE2DMS | 3 | UnusedField_NothingToDefine | code-derived |
| 6 | TEXTURE2DMSARRAY | 4 | FirstArraySlice, ArraySize | code-derived |

DSV has no BUFFER shape and no component-mapping word.

## Tests

- `hle::d3d12_xs::tests::every_view_dimension_matches_the_documented_width` pins the
  full matrix above; it runs in the Windows loader tests.
- `hle::d3d12_xs::tests::the_loader_buffer_srv_words_match_the_host_struct_offsets`
  and `the_loader_buffer_uav_words_match_the_host_struct_offsets` pin the observed
  buffer unions with `offset_of!`.
- Evidence for the observed rows: `docs/evidence/2026-12-03/2026-12-03-native-buffer-srv-field-mapping.md`
  and `docs/evidence/2026-12-03/2026-12-03-native-uav-descriptor-and-depth-wall.md`.
