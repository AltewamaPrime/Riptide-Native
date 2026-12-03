# UAV descriptor: union at word 2, named-field test passes; the wall moves to a depth-53 UAV

**Run 224, 2026-12-03.** `tools/run-wall.py`, release runner `747EADE1...`,
`RIPTIDE_D3D12_REAL=1`, `RIPTIDE_DEVICE_REMOVED_PROBE=1`,
`RIPTIDE_PHASE_PROBE=1`, `RIPTIDE_LIST_TRACE=1`.

## The UAV layout

`D3D12_UNORDERED_ACCESS_VIEW_DESC` has no `Shader4ComponentMapping`, so its
union starts at word 2. `D3D12_BUFFER_UAV` is FirstElement (u64) at 8-15,
NumElements 16, StructureByteStride 20, CounterOffsetInBytes 24-31, Flags 32;
the loader's words are `0 Format, 1 Dimension, 2/3 FirstElement, 4 NumElements,
5 StructureByteStride, 6/7 CounterOffset, 8 Flags`. The loader already copies the
console words in place; `console_view_width` returns those PC widths.

Tests added:

- `the_loader_buffer_uav_words_match_the_host_struct_offsets` asserts the field
  offsets (Anonymous 8; FirstElement 0, NumElements 8, Stride 12,
  CounterOffset 16, Flags 24 within the union) and the loader word positions.
- `a_minimal_host_buffer_uav_with_named_fields_is_accepted` creates the same
  460,800-byte UAV buffer and a named-field `D3D12_BUFFER_UAV`
  (`Format=UNKNOWN`, `FirstElement=0`, `NumElements=0x1c200`,
  `StructureByteStride=4`, `CounterOffsetInBytes=0`, `Flags=NONE`) on a real
  device; `GetDeviceRemovedReason` is `S_OK`.
- 235 tests pass.

## Run 224

The UAV descriptors now write real bytes, e.g.:

```text
D3D12-VIEW descriptor Device.CreateUnorderedAccessView
  host_handle=0x2390698a5e0 dwords=[3c3e5000, 00000003, 00002303, 504f6c02,
                                    00000004, 00002304, 00000000, 00000000]
```

The run advances from 25 to **59 presents**. The first removal moves to a
different UAV:

```text
D3D12-VIEW desc Device.CreateUnorderedAccessView
  resource=0x23a1828e0a0 resource_dim=3 resource_w=768 resource_h=768
  resource_mips=1 resource_fmt=0x35 resource_flags=0x80300006
  host_res_dim=3 host_res_fmt=0x28 host_res_flags=0x2 title_va=0xdb15a0000
  title_format=0x38 host_format=0x38
  words=[00000038, 00000005, 00000000, 00000000, 00000006, 00000000]
D3CALL-TRANSITION seq=5412 label=Device.CreateUnorderedAccessView
  before=Some(0) after=0x887a0001
D3D12-VIEW descriptor ... host_handle=0x23906994f00 dwords=[0, 0, 0, 0, 0, 0, 0, 0]
```

The console resource is format **53** (depth), 768x768x6, hosted as
`D32_FLOAT` (0x28) with `ALLOW_DEPTH_STENCIL`. The UAV names format **0x38**
(56) with `ViewDimension=5` (TEXTURE2DARRAY), array size 6. That is a
depth-resource UAV with a colour format on a depth stand-in; the host rejects it
before writing (all-zero slot). This is the new named wall, not the UAV field
mapping.

## Wall state

- UAV descriptor path: verified by the named-field device test and real written
  bytes; the run advances past the UAVs to 59 presents.
- New wall: `Device.CreateUnorderedAccessView` on the depth-53 resource
  (host D32_FLOAT), view format 0x38, dimension 5, array size 6.
- `PHASE-GUARD` hits = 0; slot-25 pipeline calls = 0.
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.
