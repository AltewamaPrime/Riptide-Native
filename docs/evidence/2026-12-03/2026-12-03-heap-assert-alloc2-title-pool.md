# The “heap” breakpoint was slot 108; the next wall was the title pool

**Runs:** 78 (slot 108), 79 (title pool), 2026-12-03.

## `+0xabfe1b` is not a heap validator

The instruction is:

```text
00abfe15: cmp dword ptr [rsi+4], 0
00abfe19: je  0x140abfe1c
00abfe1b: int3
```

and it follows `call qword ptr [rax+0x360]`. `0x360 / 8 = 108`: the console
`ID3D12Device8::GetResourceAllocationInfo2` slot. `rsi` is the private-heap
block holding the **output** of that call; the title asserts when the high dword
of the returned size is not zero. Our device table left slot 108
unimplemented, so the out struct was stale. The `owner=private/heap` line is the
breakpoint reporter's memory kind, not a heap-owner mismatch.

Reference: `victory-gpu/src/resource.rs:934-1009` (`AllocationInfo1`, `place`):
`(out, this, visible, count, descs, each)`, with `each = {offset, alignment,
size}` per 72-byte description and a total `{size, alignment}`. The loader now
implements slot 108 in `hle/d3d12_xs.rs` by calling the host
`GetResourceAllocationInfo` for each description and packing the offsets, sizes
and total, matching `place`.

TDD: `allocation_info2_packs_each_resource_and_total` was written first and
failed with `cannot find function get_resource_allocation_info2`; it now passes
and asserts two resources at offsets 0 and 4096, alignments `0x1000`, total
`12_288`.

## Run 78: slot 108 clears `+0xabfe1b`

```text
D3D12-ALLOC2 size=4194304 alignment=4194304 visible=1 count=1 from=game_scarlett_master.exe+0xabfe0d
break_ab=0
```

The next first failure was `+0xcc2936`, immediately after explicit
`CreatePlacedResourceX` calls at `0xd57c00000`:

```text
D3D12-RESOURCE request va=0xd57c00000 ... flags=0x1 ... format=28 sample=4
D3D12-PAGE-POOL resource va=0xd57c00000 outside every registered pool -> E_INVALIDARG
```

`0xd57c00000` is inside the title's 0x283 pool (`0xd49400000 + 0xe800000`), which
is committed but never passed to `RegisterPagePool`. The reference
`create_at_address` does not require a registered page pool; it hands out a
committed resource at the address.

## Named title-pool deviation

`create_placed_resource_impl` now allows a 40-bit address outside the registered
page pool when it is inside the 0x283 pool and the page is committed/mapped.
It creates a real committed host resource from the console resource record and
logs:

```text
D3D12-PAGE-POOL title-pool va=... base=0xd49400000 (0x283, committed; creating a
real committed host resource from the console record; named deviation)
```

Normal `CreatePlacedResourceX` calls still require a registered pool. Removal
condition: the title registers the 0x283 pool with `RegisterPagePool` or the
real creator path is found; then this bypass is deleted.

## Run 79: title-pool clears `+0xcc2936`

```text
D3D12-RESOURCE backing va=0xd57c00000 class=title-pool/committed kind=gpu-local
  host=... size=0x400000 align=0x400000
D3D12-PAGE-POOL title-pool va=0xd58000000 ...
break_ab=0  break_cc=0  pso=53  removed=0
FENCE-ORACLE stage=CBV completed=0x1 removed=false
```

Resources at `0xd57c00000` and the smaller title-pool addresses are created; the
views succeed. Fence still `0x1`; PSOs 53; no `DEVICE-REMOVED`.

## New first failure

```text
EXCEPTION first code=0xc0000005 rip=... game_scarlett_master.exe+0x24840c5
  info1=0x48
EXCEPTION regs rax=0x0 rsi=0x0 rdx=0x0 rbx=0x1962f5c03d8 ...
```

It follows the 540-byte placed buffer at `0xd579c6c80` (`Device.CreatePlacedSRVX`
with `view0=0`, buffer format 0). The title dereferences a null pointer at
`+0x48`; the next slice is that AV and the 540-byte buffer view, not the heap
allocator and not slot 108. The host resource/view was created; the descriptor
or the title object it returns is the candidate, so the next question is which
pointer the title thinks is non-null at `+0x24840c5`, not an allocator check.

## Open records

- Placed-resource contents are still unfilled until first use; the 540-byte
  buffer view is an example of a resource whose data has not been copied.
- `#344 pitch_texels` remains queued; no `xg.rs` change until the title call
  site is checked.

No dump retained (launcher removed 22,200,129 bytes; cache `temp` empty), no
upload.
