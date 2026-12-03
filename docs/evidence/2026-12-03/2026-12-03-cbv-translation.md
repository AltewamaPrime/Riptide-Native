# CBV translation: upload copy, 256-byte size, and the pool registry gap

**Run:** `riptide-probe-64-cbv-translate-final` (2026-12-03), bounded, one title
instance. Probe set: `RIPTIDE_DEVICE_REMOVED_PROBE=1`,
`RIPTIDE_FENCE_ORACLE=1`, `RIPTIDE_CBV_PROBE=1`. The crawl fallback
`RIPTIDE_CBV_UNTRANSLATED` was **not** set.

## Decision and reference

The CBV is translated, not dropped. The reference policy was read from
`public-v082/crates/victory-gpu/src`:

- `descriptor.rs:1813-1818`: `create_cbv` records `View::Constant(address, size)`;
  the title descriptor is not forwarded.
- `draw.rs:4725-4730`, `:4970-4980`: a table holding a constant buffer is made
  fresh for the draw; `scratch_held(size)` gives a 256-byte-aligned upload buffer
  and `defer_constants(to, source, size, slot)` records a fill step.
- `host.rs:8578-8582`, `:8674-8677`: the fill is deferred and performed when the
  list is **submitted**; `scratch_alloc` rounds the length up to 256.
- `descriptor/host.rs:5516-5519`, `:4387-4390`: the host size is
  `size.min(64 << 10).next_multiple_of(256)`.

So the authoritative timing is **submission**, not view creation and not a
per-draw snapshot after the table exists. `constant_bytes(0x80)` is `0x100`;
the 64 KiB cap is the shader-index limit.

## Implementation

`crates/riptide-loader/src/hle/d3d12_xs.rs`:

- `constant_bytes(size)`: `size.min(64 << 10).next_multiple_of(256)`.
- `constant_upload(device, title, size, host_handle)`: a real host upload buffer
  (`D3D12_HEAP_TYPE_UPLOAD`, `D3D12_RESOURCE_STATE_GENERIC_READ`), buffer
  `Layout=ROW_MAJOR (1)`, persistently mapped. (The first attempt used layout
  `0`/`UNKNOWN`; the host rejected it with `0x80070057`, the same
  `E_INVALIDARG` the loader's own `host_resource_desc` avoids by setting `1`
  for buffers.)
- The title bytes are copied into the upload buffer; the rounded tail is zeroed.
  The source is the title VA, checked with `desc_readable` (`MEM_COMMIT`, not
  `PAGE_NOACCESS`/`PAGE_GUARD`); an unreadable source is a loud
  `CBV-SOURCE-UNREADABLE`, not a zero-filled substitute.
- The host descriptor is rebuilt with `BufferLocation = upload_gpu` and
  `SizeInBytes = constant_bytes(title_size)`. The title's original 16-byte
  descriptor is not forwarded.
- Initial fill at creation makes the descriptor valid; `refresh_constant_uploads()`
  re-copies every live upload at the `Queue.ExecuteCommandLists` / `X` submit
  entry. The loader has no host submit yet (#56), so the refresh hook is not
  executed in this run; the submission refresh is the policy, not a
  creation-time snapshot. The upload buffers are persistent per `(title, size,
  host descriptor handle)` and are not released yet; that lifetime/recycling
  difference from the per-list scratch pool is a known follow-up.

## Run 64: the CBV no longer removes the device

```text
5430: CBV-PROBE handle=0x6780320 host_handle=0x15084790320 offset=0x320 index=25 stride=32
      shadow_bytes=10485760 logical_bytes=39845888 host_bytes=32000000
      in_shadow=true in_host=true buffer_location=0x749401b00 size_in_bytes=0x80
      location_256_aligned=true size_multiple_256=false size_in_cbv_limit=true
      desc=[0x49401b00,0x7,0x80,0x7ff8] page=Committed { backing: 18752, offset: 0 }
      readable=true pool=none resource=none
5431: CBV-TRANSLATE create heap_type=2 node=(0,0) dim=1 width=256 height=1
      depth=1 mips=1 format=0 sample=1 layout=1 flags=0 state=0x800
5432: CBV-TRANSLATE title=0x749401b00 size=0x80 host_bytes=0x100
      host_handle=0x15084790320 upload_host=0x14f9faa4720 upload_gpu=0x11e1f000
      pool=None page=Committed { backing: 18752, offset: 0 } resource=none
5434: FENCE-ORACLE stage=CBV completed=0x1 removed=false first=false
```

The shadow now holds the host descriptor bytes, not the console descriptor:

```text
5449: BEHAVIOR last_view shadow_bytes32=
      00f0e11100000000 00010000 7d6bcb1b 00f0e11100000000 c087470000008000
```

`00f0e11100000000` is `0x11e1f000`; `00010000` is `0x100`. The host CBV points
at the upload buffer with the 256-byte size.

There is **no** `DEVICE-REMOVED` line and **no** `D3D12: Removing Device` in the
run (`removed_lines=0`). The earlier first-stage CBV removal is gone.

## The new first failure (not the CBV)

The title moves past the CBV to a separate gap:

```text
5440: MISSING-CALL xg_xs.dll!XGSuggestSwizzleMode from game_scarlett_master.exe+0x4eccca7 -> 0x80004001
5443: MISSING-CALL xg_xs.dll!XGCreateTextureComputer from game_scarlett_master.exe+0x16f7146 -> 0x80004001
5445: EXCEPTION first code=0xc0000005 rip=0x7ff8cb2971fb game_scarlett_master.exe+0x16f71fb
```

That is the next slice: `xg_xs.dll` texture-computer/swizzle support. It is not a
CBV or descriptor-layer failure.

## The pool registry gap

The registered page pool is `0xe1c800000` (`D3D12-PAGE-POOL register ...`), but
the CBV is in the title's own pool at `0x749400000` in run 64:

```text
4018: POOL-CURSOR start pool=0x749400000 block=0x74b410000 offset=0x2010000 size=0x4000000
5406: D3D12-VIEW Device.CreatePlacedSRVX placed ... address=0x749400000 ... width=6144
5407: DESC-PLACED-RESOURCE unavailable address=0x749400000 ... reason=no host resource at this title address
5408: D3D12-VIEW Device.CreatePlacedSRVX placed ... address=0x749401800 ... width=768
5409: DESC-PLACED-RESOURCE unavailable address=0x749401800 ... reason=no host resource at this title address
```

No `D3D12-RESOURCE request va=0x7494...` line exists, and `CreatePlacedResourceX`
was not called for that address: the title created placed **views** there, but
the loader registered no resource for them. `resource=none` in the CBV probe is
that gap.

The CBV copy still works because the CBV's source is the title's committed page
(`page=Committed`, `readable=true`), not the missing host resource. An SRV/UAV
translation that needs the host resource's `GetGPUVirtualAddress` cannot proceed
until the title's pool resource is created and registered. The registry entry is
therefore required for the descriptor layer, but not for the CBV byte copy.

## Crawl aid, not a fix

`RIPTIDE_CBV_UNTRANSLATED=1` is implemented for the case where the source cannot
be read or the upload cannot be made: it logs
`CBV-UNTRANSLATED title=... size=... handle=...`, writes a **null** descriptor
to the host slot and the title shadow, and returns success so the run can
continue. It does not forward the invalid descriptor. The default is
`CBV-TRANSLATE-FAILED` and `E_FAIL`: translate or fail loudly, never a silent
drop. The crawl aid was not used in run 64 and is not a fix.

No dump retained (the launcher removed the 21,838,510-byte dump; cache `temp`
empty), no upload.
