# Buffer SRV fields mapped by name; the live run still flips at the SRV on a valid structured record

**Run 216, 2026-12-03.** `tools/run-wall.py`, release runner `76A48FA4...`,
`RIPTIDE_D3D12_REAL=1`, `RIPTIDE_DEVICE_REMOVED_PROBE=1`,
`RIPTIDE_PHASE_PROBE=1`, `RIPTIDE_LIST_TRACE=1`.

## Console SRV layout

The console SRV description carries one padding word at index 3 because the
union follows `Shader4ComponentMapping` and the union contains a 64-bit
`FirstElement`, so the union starts at word 4; the host union starts at word 3.
The buffer union is, in order:

```text
FirstElement (u64, words 4-5), NumElements (word 6),
StructureByteStride (word 7), Flags (word 8)
```

`widen_view_desc` now maps the buffer by name: header, then the union shifted
down one word. The earlier index inference read `NumElements` from the padding
word and `StructureByteStride` from `NumElements`, which is why `0x1680000`
looked like a stride.

- `a_console_buffer_srv_maps_its_fields_by_name` asserts the real log record
  `[0x27, 1, 0x1688, 0, 0, 0, 0x01680000, 0, 1]` becomes the host record
  `[0x27, 1, 0x1688, 0, 0, 0x01680000, 0, 1]` (FirstElement 0, NumElements
  `0x01680000`, stride 0, RAW flag 1) and that TYPELESS without RAW is refused.
- `a_six_word_texture2d_srv_gets_the_seventh_host_word` covers the direct
  texture layout and the seventh host word.
- 229 tests pass.

## Run 216

The first transition is still `Device.CreateShaderResourceView`, but the record
is now a **valid structured buffer**:

```text
D3D12-VIEW desc Device.CreateShaderResourceView resource=0x2239cd022e0
  resource_format=0x0 title_format=0x0 host_format=0x0
  words=[00000000, 00000001, 00001688, 00000000, 00000000, 0001c200, 00000004, 00000000]
  raw  =[00000000, 00000001, 00001688, 00000000, 00000000, 00000000, 0001c200, 00000004, 00000000, 00000000, ...]
DEVICE-REMOVED-TRANSITION first=true label=Device.CreateShaderResourceView
  before=0x00000000 after=0x887a0001 (DXGI_ERROR_INVALID_CALL)
```

Host fields: `Format=UNKNOWN`, `FirstElement=0`, `NumElements=0x1c200`,
`StructureByteStride=4`, `Flags=0`. The resource is 460,800 bytes and
`0x1c200 * 4 = 460,800`, so the view covers it; this is a valid structured
buffer SRV. The descriptor field-order wall is cleared at the descriptor level,
but the live removal still flips on the same call, so the remaining cause is not
the buffer field order (nor the texture width).

`PHASE-GUARD` hits = 0; slot-25 pipeline calls = 0. The bind is still ahead.

## Wall state

- The buffer mapping is fixed and unit-tested; the earlier `0x1680000` is
  NumElements (a size/count), not a stride.
- The run still stops at the SRV on a valid description; naming the remaining
  cause needs the device-removal oracle beyond this call (the debug layer/info
  queue is unavailable in this environment).
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.

## Run 217: the resource is a buffer, not a texture

`D3D12-VIEW desc` now logs the resource record at the view call. The failing
structured-buffer SRV reports:

```text
resource=0x25e5cbecd50 resource_dim=1 resource_w=460800 resource_h=1
resource_mips=1 resource_fmt=0x0 resource_flags=0x4
host_res_dim=1 host_res_fmt=0x0 host_res_flags=0x4 title_va=0xd57a20000
words=[00000000, 00000001, 00001688, 00000000, 00000000, 0001c200, 00000004, 00000000]
```

The console and host resource are both `D3D12_RESOURCE_DIMENSION_BUFFER`, format
`UNKNOWN`, flags `ALLOW_UNORDERED_ACCESS`; the SRV is a structured buffer over
it (`NumElements=0x1c200`, `StructureByteStride=4`, 460,800 bytes). There is no
texture/buffer mismatch to remap. `a_console_buffer_resource_and_its_srv_keep_buffer_types`
asserts the real resource/view pair (230 tests).

Run 217 still brackets `Device.CreateShaderResourceView` to `S_OK ->
0x887A0001`; the removal is not the resource/view type pair either. The next
differentiator is outside this pair (the device-removal oracle / debug layer).

## Run 218: the handle, heap and resource pointer are valid

The view log now carries the host heap COM pointer, its host type/flags/slots,
the handle index, and whether the resource wrapper is registered and its host
pointer matches. In run 218 the two texture SRVs that succeed and the buffer SRV
that fails share the same heap:

```text
texture  fmt=0x3e dim=3  heap=0x1495ce2cd70 kind=0 flags=0x1 slots=1000000 stride=32
          handle_index=79 heap_ok=true resource_registered=true resource_host_matches=true  (succeeds)
texture  fmt=0x13 dim=3  heap=0x1495ce2cd70 kind=0 flags=0x1 slots=1000000 stride=32
          handle_index=82 heap_ok=true resource_registered=true resource_host_matches=true  (succeeds)
buffer   fmt=0x0  dim=1  heap=0x1495ce2cd70 kind=0 flags=0x1 slots=1000000 stride=32
          handle_index=83 heap_ok=true resource_registered=true resource_host_matches=true  (flips)
```

No `HEAP-VIEW-MISMATCH` is emitted. The handle is 32-byte aligned inside a
shader-visible CBV/SRV/UAV heap (kind 0, flags 0x1, 1,000,000 slots), the
resource pointer is the registered host COM resource (not the wrapper), and the
only difference from the succeeding views is the buffer view itself. The
requested handle/offset/pointer checks do not expose an out-of-range or stale
argument, so there is no offset or unwrap to fix from this evidence.

`a_view_handle_is_valid_at_the_last_heap_slot_and_not_one_past` covers the bound
(the last slot maps, one past is refused); 231 tests pass. The same-call bracket
still reads `S_OK -> 0x887A0001` on the buffer SRV.

## Wall state

- Handle range, alignment, heap type/shader visibility, and resource
  registration are all valid; the remaining variable is the host's acceptance
  of this buffer SRV, not the handle plumbing.
- `PHASE-GUARD` hits = 0; slot-25 pipeline calls = 0.
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.

## Run 220: global cross-thread oracle names the buffer SRV, no overlap

`bracket_call` now records every instrumented host call in a global sequence
(`seq`, thread, label, before/after, monotonic start/end) and dumps the last 32
records plus every call whose window overlaps the first transition. Run 220:

```text
D3CALL-TRANSITION seq=241 tid=10844 label=Device.CreateShaderResourceView
  before=Some(0) after=0x887a0001 start_ns=2755771800 end_ns=2756471000
(no D3CALL-OVERLAP lines)
```

The first `S_OK -> INVALID_CALL` transition is the buffer SRV on tid 10844, with
no recorded host call overlapping its window. The next check (resource heap,
flags, desc beyond the view) reports:

```text
resource_heap_type=1 (DEFAULT, committed) host_res_dim=1 w=460800 h=1 depth=1
mips=1 fmt=0x0 flags=0x4 layout=1 (ROW_MAJOR) sample=1
title resource: dim=1 width=460800 fmt=0x0 flags=0x4
heap=0x11ec9f69440 kind=0 flags=0x1 slots=1000000 stride=32 index=83 heap_ok=true
```

All of those are valid for a structured buffer SRV. The oracle therefore names
the buffer SRV as the cause, and the resource heap/flags/desc do not expose the
invalid field; naming it needs the device-removal oracle inside the host (debug
layer/info queue, unavailable here).

## Wall state

- The buffer SRV is the first transition by the cross-thread oracle; the call is
  not a detector for an overlapping thread.
- `PHASE-GUARD` hits = 0; slot-25 pipeline calls = 0.
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.

## Run 221: the host wrote no descriptor for the buffer SRV

The view probe now reads the 8 dwords the host actually wrote at the CPU
descriptor handle. The texture SRVs and the buffer SRV in the same heap:

```text
texture host_handle=0x1ea06260a40 dwords=[e9c00000, 00000002, 00070020, 302f2e02, 154209ff, 0000059f, 03000000, 00000000]
buffer  host_handle=0x1ea06260a60 dwords=[00000000, 00000000, 00000000, 00000000, 00000000, 00000000, 00000000, 00000000]
```

The buffer slot is **all zeros**: the host call produced no descriptor and the
device was removed on that call. The input description it received is at the PC
offsets, not at 2-5:

```text
words=[00000000, 00000001, 00001688, 00000000, 00000000, 0001c200, 00000004, 00000000]
       Format   Dim      Mapping  FirstLo  FirstHi  NumElements  Stride  Flags
```

So the host saw `NumElements=0x1c200` and `StructureByteStride=4`, not zero; the
"two words late" input-shift is not the state of this build (and the texture
views at the same heap, with the union at word 3, do write real descriptors).
The zero output means the host rejected or no-op'd the call before writing, so
the descriptor layout is not proven by these bytes; the host's own reason is
still needed.

## Wall state

- The host descriptor at the buffer SRV is zero; the texture descriptors in the
  same heap are real. The input desc is at the documented PC offsets.
- `PHASE-GUARD` hits = 0; slot-25 pipeline calls = 0.
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.

## Run 222: the union is at word 4, the direct copy is correct, the wall moves

The device-gated minimal test
`a_minimal_host_buffer_srv_with_named_fields_is_accepted` creates the 460,800-byte
DEFAULT buffer with `ALLOW_UNORDERED_ACCESS` and the named-field
`D3D12_SHADER_RESOURCE_VIEW_DESC` (`Format=UNKNOWN`, `ViewDimension=BUFFER`,
`FirstElement=0`, `NumElements=0x1c200`, `StructureByteStride=4`, `Flags=NONE`)
and passes: the host accepts it and `GetDeviceRemovedReason` is `S_OK`.

The offset test then found the real layout: `offset_of!(D3D12_SHADER_RESOURCE_VIEW_DESC,
Anonymous) == 16`, not 12. The union is 8-byte aligned because `FirstElement` is
`u64`, so word 3 is padding and the union starts at word 4:

```text
0 Format, 1 ViewDimension, 2 Shader4ComponentMapping, 3 padding,
4/5 FirstElement, 6 NumElements, 7 StructureByteStride, 8 Flags
```

The console record has exactly these offsets, so the loader must copy the words
**in place**, not shift them. `host_view_width` now includes the padding word
(BUFFER SRV 9, TEXTURE2D 8, TEXTURE2DARRAY 10, ...), `console_view_width` equals
it, and `widen_view_desc` copies directly (only the format word is rewritten).
233 tests pass, including the device test and the offset test.

Run 222 under the harness:

```text
D3D12-VIEW descriptor Device.CreateShaderResourceView host_handle=0x1d0869ca5c0
  dwords=[3c360000, 00000003, 00002303, 504f6c02, 00000004, 00002304, 3c360000, 00000003]
```

The buffer SRV now writes a real descriptor (the earlier slot was all zeros).
The run reaches 25 presents and the first removal transition moves to a new
call: `Device.CreateUnorderedAccessView`, seq=4376, tid=9984, before S_OK,
after 0x887A0001. The buffer SRV wall is cleared; the UAV is the new named wall.

## Wall state

- Buffer SRV: fixed; the direct word-4 copy matches the host struct and writes a
  descriptor.
- New wall: `Device.CreateUnorderedAccessView` (buffer/UAV desc to be mapped the
  same way; the UAV union has no SRV padding word).
- `PHASE-GUARD` hits = 0; slot-25 pipeline calls = 0.
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.

