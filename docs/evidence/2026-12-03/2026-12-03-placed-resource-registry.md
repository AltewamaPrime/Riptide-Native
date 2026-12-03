# Placed-resource registry: the real records, the on-demand deviation, and the next path wall

**Runs:** probe 67 (origin evidence), 71/72 (registry), 2026-12-03.

## Where the resources come from

All three placed views at `0xd49400000`, `0xd49401800`, `0xd49402000` come
from the same title caller:

```text
PLACED-PROBE ... caller=game_scarlett_master.exe+0x4ecc821
```

The title passes a 14-dword **resource record** plus a 16-dword view record.
The records are complete resource descriptions; the view record is not used as
the resource source:

```text
0xd49400000 buffer: [1,0,0,0,6144,0,1,65537,0,1,0,1,0,212]
0xd49401800 buffer: [1,0,0,0,768,0,1,65537,0,1,0,1,0,212]
0xd49402000 texture: [3,13,0,0,256,0,128,65537,61,1,0,261,3145728,65537]
```

The texture record is dimension 3, 256×128, format 61 (BC7), layout `0x105`
(4 KiB_S), flags `0x300000`; the `XG-TEXTURE create` line for the same texture
computed `layout=0x105 size=32768`. XG only computed the layout; it did not
create the resource, and the title never called `CreatePlacedResourceX` for
these addresses.

The registered page pool is `0xe1c800000`; these addresses are in the title's
own committed pool at `0xd49400000` (`POOL-CURSOR`, `page=Committed`,
`allocation_base=0xd49400000`). The page-pool gate therefore refused them
(`D3D12-PAGE-POOL resource ... outside every registered pool`). This is not a
broken registration: the title placed the resources itself and expects them to
exist at those addresses.

Reference: `victory-gpu/src/resource.rs:3583-3589` and `:3697-...` (`texture_at`)
creates a real resource on first use from the same 14-dword record, keyed by
`(address, description)`. `create_at_address` hands out a committed resource
with the title address as its backing (`Backing::Address`), not a host placement
over the title pages. Buffers use the shadow/buffer-copy path. The fill of the
host copy is deferred to first use.

## Implementation

`crates/riptide-loader/src/hle/d3d12_xs.rs`:

- `placed_resource_desc(&[u32; 14])` reads the console resource record into the
  56-byte `ResourceDesc`, clears the two layout-filler words, and rejects a
  record that is not a resource. This is the only source of the on-demand
  description; the view record is not used.
- `create_placed_view_impl` first looks up the registered resource. If absent,
  it creates the real host resource on demand from that record. The normal
  `CreatePlacedResourceX` path still requires a registered page pool; the
  on-demand path bypasses that gate **only** for the placed-view record.
- The on-demand path uses the committed host resource (`create_gpu_local_resource`)
  rather than a host placement over the title pages, matching the reference's
  `create_at_address`/`Backing::Address` behavior. The resources are keyed by
  the title address, as the existing registry does.

**Named deviation:** the title expects pre-existing resources at
`0xd49400000`/`0xd49401800`/`0xd49402000` and never calls
`CreatePlacedResourceX`; the loader creates real committed host resources on
demand from the console resource record. Removal condition: the title's actual
creator call (or the pool registration feeding it) is found and implemented;
then this path is deleted and the view lookup finds the normally registered
resource.

**Data gap:** the committed host resources are created with the correct
description but their contents are not yet copied from the title's tiled memory.
The reference fills its host copy on first use; this loader has no draw/first
use yet. The view creation is valid, and the next wall occurs before any draw.
Removal condition: implement the first-use fill (the same `texture_at`/`hosted`
path) before a draw binds these resources.

## TDD

The registry test was written first:

```rust
fn a_placed_view_reads_the_resource_record_not_the_view() { ... }
```

It failed with `cannot find function placed_resource_desc`; after the parser and
the on-demand path it passed. The test explicitly checks the texture record
(dimension 3, 256×128, format 61) and the 6144-byte buffer record, and asserts
that the view's zero word is not used as the resource width.

## Run 72: resources real, views succeed

```text
5417: D3D12-RESOURCE backing va=0xd49400000 class=ReadOccasionally/on-demand kind=gpu-local
      host=0x1af187f19d0 gpu=0x11e05000 size=0x10000 align=0x10000 watch_bytes=6144
5419: D3D12-VIEW Device.CreatePlacedSRVX call address=0xd49400000 ...
5421: D3D12-VIEW Device.CreatePlacedSRVX n=2 address=0xd49400000 ...
5432: D3D12-RESOURCE backing va=0xd49401800 ... watch_bytes=768
5435: D3D12-VIEW Device.CreatePlacedSRVX n=3 address=0xd49401800 ...
5481: D3D12-RESOURCE backing va=0xd49402000 class=ReadOccasionally/on-demand kind=gpu-local
      host=0x1af2a49dee0 gpu=0x0 size=0x10000 align=0x10000 watch_bytes=65536
5485: D3D12-VIEW Device.CreatePlacedSRVX n=4 address=0xd49402000 ...
```

Verification counts:

```text
created=3  pso=53  removed=0
3146: FENCE-ORACLE stage=CBV completed=0x1 removed=false
```

- Three real host resources were created; all three placed views succeed.
- Fence still `0x1`; PSOs still 53; no `DEVICE-REMOVED`.

## The breakpoint remains, and it is not the placed resource

`game_scarlett_master.exe+0xf2cc4b` is still the first breakpoint. The three
resources exist and the views return success, so the registry did not cause it.
The breakpoint report is a **title path-key assert**:

```text
BREAKPOINT path key buffer: appdata0.rpf
BREAKPOINT path key buffer: ppdata0.rpf
...
BREAKPOINT path key buffer: data0.rpf
...
BREAKPOINT path key literal: D:\LocalDumps
...
```

The function at `+0xf2cc4b` is an `int3` after a call returns 0; the report dumps
a path-key table. It follows the DStorage `Factory.CreateStatusArray` /
`Factory.CreateQueue` calls from `+0x28c9526` / `+0x28c95ca`, and the title's
earlier file probes are `G:\packs.rpf`, `G:\textures.rpf`, `G:\audio.rpf`,
`G:\script.rpf` (`TITLE-PATH`). This is the path/RPF/storage resolver, not a
D3D12 descriptor. The next slice is that path-key lookup; the registry slice is
complete for the placed resources.

No dump retained (launcher removed 21,981,302 bytes; cache `temp` empty), no
upload.
