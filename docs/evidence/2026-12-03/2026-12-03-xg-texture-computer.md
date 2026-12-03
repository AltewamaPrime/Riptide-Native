# XG texture computer: the real object, and the next registry wall

**Run:** `riptide-probe-66-xg-verified` (2026-12-03), bounded, one title
instance. Probes: `RIPTIDE_DEVICE_REMOVED_PROBE=1`,
`RIPTIDE_FENCE_ORACLE=1`, `RIPTIDE_CBV_PROBE=1`.

## What the reference says

Reference: `public-v082/crates/victory-hle/src/modules/xg.rs`.

### `XGSuggestSwizzleMode` (`:50-86`)

It writes `0x100 | suggested(desc).0`:

| Description | Returned layout | `riptide_texture` mode |
|---|---|---|
| 1D texture | `0x100` | `Swizzle::LINEAR` (0) |
| depth-stencil target | `0x118` | `Swizzle::SW_64KB_Z_X` (24) |
| render target | `0x11b` | `Swizzle::SW_64KB_R_X` (27) |
| ordinary 2D/3D/cube | `0x105` | `Swizzle::SW_4KB_S` (5) |

The translator documents this as the **older optimal-mode rule**, not the newer
`XGSuggestSwizzleMode` heuristic: “the rule of the library's older optimal-mode
function (any size, 2D, 3D and cubes alike); `XGSuggestSwizzleMode` itself is
newer than every copy we could check” (`xg.rs:54-57`). This slice follows the
reference exactly and does not invent a newer heuristic.

### `XGCreateTextureComputer` (`:88-135`, `:278-598`)

It is **not** a structure the title fills. It returns an opaque
reference-counted object (`Box<Computer>`) whose first word is a static vtable:

- `0x00` add_ref
- `0x08` release
- `0x10` layout: fills a 0x1b40-byte `LayoutOut` with size, alignment, mip
  count, planes, and per-mip offsets/pitches/tail placement
- `0x30` element offset: `(plane, mip, x, y, z/slice, sample, bit*) -> u64`
- `0x40` copy into tiled memory
- `0x48` copy out of tiled memory
- `0x50` 64 KiB tiling (`PackedMips`, tile shape, subresource tilings)
- the other slots return `E_NOTIMPL`

The title stores the out-pointer and calls it back. The previous AV at
`game_scarlett_master.exe+0x16f71fb` happened because the export returned
`E_NOTIMPL` and left the pointer null; the title did not null-check it.

## Implementation

`crates/riptide-loader/src/hle/xg.rs` ports the reference onto
`riptide_texture`:

- `ResourceDesc` is the 0x38-byte console description.
- `suggested` maps flags/dimension to `Swizzle`; the export returns
  `0x100 | mode`.
- `XGCreateTextureComputer` builds a real `Box<Computer>` with a static vtable,
  refcount, description, mip count, and `Texture` layout.
- `layout`, `element_offset`, `copy_into`, `copy_from`, and `tiling` are real and
  use `riptide_texture`'s `Layout::offset`/`tile`/`detile`, not hard-coded
  modes. The 15-mip output structs are the reference's sizes (0x70 / 0x6c8 /
  0x1b40).
- `riptide-texture` gained `Layout::desc()` and `Layout::is_thick()` for the
  port.
- `hle/mod.rs` registers `xg::module()` for `xg_xs.dll`; `bind.rs` claims
  `XGSuggestSwizzleMode` (3 args) and `XGCreateTextureComputer` (2 args).

## TDD evidence

The tests were written before the implementation and watched fail:

1. `cargo test -p riptide-loader --lib hle::xg` initially failed to compile:
   `XGSuggestSwizzleMode` / `XGCreateTextureComputer` not found.
2. After the object/types existed but before the methods, the tests failed with
   `XG-UNUSED` returning `E_NOTIMPL`:
   `left: 2147500033, right: 1048` for `element_offset`, and
   `left: -2147467263, right: 0` for the copy.
3. The global claim test failed before the claims were added:
   `XGCreateTextureComputer has no SignatureClaim`.
4. After the methods/claims: `hle::xg` tests pass, and the full loader suite is
   175 passed.

## Run 66: the XG wall is cleared

```text
5443: XG-TEXTURE create width=256 height=128 format=61 layout=0x105 size=32768 mips=1
```

Verification counts from the same log:

```text
pso=53  removed=0  av16f71=0  xg_create=1  xg_missing=0
3146: FENCE-ORACLE stage=CBV completed=0x1 removed=false first=false
```

- `XG-TEXTURE create` is present.
- `MISSING-CALL xg_xs` is absent.
- The AV at `game_scarlett_master.exe+0x16f71fb` is absent.
- The fence is still `0x1`; PSOs are still 53; there is no `DEVICE-REMOVED`.

## The next first failure: the unregistered placed resource

Immediately after the XG object is created, the title creates a placed SRV for a
3D texture at `0xd49402000`, then hits a title breakpoint:

```text
5445: DESC-PLACED-RESOURCE unregistered address=0xd49402000 dimension=3 width=256 flags=0x300000
      handle=0x3d150340 reason=CreatePlacedResourceX was never called for this title address
5448: BREAKPOINT rip=0x7ff8caaccc4b game_scarlett_master.exe+0xf2cc4b
```

The registry gap is now named, not left as `resource=none` alone. It covers the
whole title pool:

```text
5407: DESC-PLACED-RESOURCE unregistered address=0xd49400000 dimension=1 width=6144
5409: DESC-PLACED-RESOURCE unregistered address=0xd49401800 dimension=1 width=768
5430: CBV-SOURCE-UNREGISTERED title=0xd49401b00 size=0x80 page=Committed
      reason=CreatePlacedResourceX was never called for this title address
```

No `D3D12-RESOURCE request va=0xd494...` line exists. The title created placed
**views** at those addresses, but no `CreatePlacedResourceX` call registered a
resource for them. The CBV still works because its source is the committed title
page; the placed SRV cannot, because it needs a host resource to translate
against. The next descriptor job is to create/register that host resource for
the title pool, and make the breakpoint at `+0xf2cc4b` name the same address
rather than fall through.

This is the next wall, not an XG failure. The XG object is real and the previous
AV is gone.

No dump retained (launcher removed the 21,974,924-byte dump; cache `temp`
empty), no upload.
