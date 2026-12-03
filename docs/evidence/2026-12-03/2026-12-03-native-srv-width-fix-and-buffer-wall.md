# SRV width fix: the TEXTURE2D path is clear, a buffer SRV is the new named wall

**Run 215, 2026-12-03.** `tools/run-wall.py`, release runner `644BE714...`,
`RIPTIDE_D3D12_REAL=1`, `RIPTIDE_DEVICE_REMOVED_PROBE=1`,
`RIPTIDE_PHASE_PROBE=1`, `RIPTIDE_LIST_TRACE=1`.

## The fix

`create_view_impl` and `create_unordered_access_view` now rebuild the host
description at the width of the PC view struct instead of copying six words:

- `console_view_word_count` maps the method and `ViewDimension` to the PC width
  (TEXTURE2D SRV 7, TEXTURE2DARRAY SRV 9, BUFFER SRV 8, BUFFER UAV 10, ...).
- `widen_view_desc` copies only the readable console words, zero-fills the rest,
  and rewrites only the format word. A six-word TEXTURE2D record therefore
  yields a seven-word host record with `ResourceMinLODClamp = 0`; a console word
  that is present is kept.
- Test `a_six_word_texture2d_srv_gets_the_seventh_host_word` asserts the width,
  the zero tail, and the kept console word. 228 tests pass.

## Run 215

The first transition is no longer the format-86 texture. It is a **buffer SRV**:

```text
D3D12-VIEW desc Device.CreateShaderResourceView resource=0x2081ace19d0
  resource_format=0x0 title_format=0x27 host_format=0x27
  words=[00000027, 00000001, 00001688, 00000000, 00000000, 00000000, 01680000, 00000000]
  raw  =[00000027, 00000001, 00001688, 00000000, 00000000, 00000000, 01680000, 00000000]
DEVICE-REMOVED-TRANSITION first=true label=Device.CreateShaderResourceView
  tid=15172 before=0x00000000 after=0x887a0001 (DXGI_ERROR_INVALID_CALL)
```

Under the PC `D3D12_BUFFER_SRV` layout this is
`Format=0x27 (R32_TYPELESS)`, `FirstElement=0`, `NumElements=0`,
`StructureByteStride=0x01680000`, `Flags=0`. A TYPELESS buffer SRV requires
`D3D12_BUFFER_SRV_FLAG_RAW` (and then stride 0); a non-RAW typed buffer names
R32_FLOAT/UINT/SINT, not TYPELESS. The exact state is the buffer description
`[0x27, 1, 0x1688, 0, 0, 0, 0x01680000, 0]`, not the TEXTURE2D width.

## Wall state

- `PHASE-GUARD` hits = 0; slot-25 `D3D12-LIST pipeline` calls = 0. The bind is
  still ahead and is not chased.
- The run stops at the buffer SRV; the format-86 texture SRV is not reached in
  this ordering, so its runtime clearing is covered by the width test, not by a
  later frame.
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.
