# Console target stand-ins: 86/115 -> 28, 67 -> 10; the `+0x344196` breakpoint cleared

**Runs:** 91 (format 86), 92 (depth + UAV), 2026-12-03.
**Command:**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-92-depth-uav -RealDevice
```

Logs: `%TEMP%\opencode\riptide-probe-91-target-format\stderr.log`,
`riptide-probe-92-depth-uav\stderr.log`. No dump retained; no upload.

## The mapping

`crates/riptide-loader/src/hle/d3d12_xs.rs` now has the explicit table

```text
TARGET_STAND_INS = [(86, 28), (115, 28), (67, 10)]
```

and applies it only to RT/UAV textures (`dimension != 1 && flags & 0x5 != 0`).
This matches the reference `public-v082/crates/victory-gpu/src/resource.rs:268-269`
and its translation order (`resource.rs:3033-3037`: `pc_format`, then
`target_format` when the target/UAV bits are set). The reference also maps the
view descriptor's format word (`descriptor.rs:1181`) with the same stand-in.

- `host_resource_desc` maps the resource format for RT/UAV textures.
- `host_view_format(view_format, resource_host_format)` maps a view's first word
  only when the resource really is in that stand-in, so a **sampled** format-67
  texture keeps 67 (the address-0 records from run 89 have flags `0x300000`).
- `create_view_impl` (SRV/RTV/DSV), `create_unordered_access_view`, and
  `create_placed_view_impl` pass the mapped word to the host and to the view
  checker; the title's descriptor is kept for logs and `note_placed`.
- `get_resource_allocation_info` keeps the console descriptors, asks the host
  with the stand-in, and records the size difference. Run 91:

```text
D3D12-ALLOC stand-in console_format=86 host_format=28
  console_bytes=7372800 host_size=15728640 delta=8355840
```

- A refused target names the failure: `TARGET-FORMAT refused target
  console_format={} host_format={} stand_in={:?} ... -> E_NOTIMPL`. The table is
  the only source of stand-ins; there is no silent pass-through for a mapped
  console target.

## Depth targets with UAV

Run 91 cleared the format-86 refusal but the `+0x344196` breakpoint fired again
on the next target: `dimension=3 2560x1440 format=19 (D32_FLOAT_S8X24_UINT)
flags=0x80300006` (depth + UAV). The host refuses depth + unordered access. The
reference handles this at `resource.rs:3020-3032`: count it, then drop the UAV
bit for the host. `host_resource_desc` now does the same and logs it once:

```text
D3D12-RESOURCE depth target drops unordered access for the host (colour twin not implemented)
```

The reference's colour twin for UAV writes to depth is **not** implemented here;
that is the remaining half of this reference behaviour, if a later pass needs it.

## Results

Run 91 (before the depth drop): `refused86=0`, the stand-in allocation line
above, then `TARGET-FORMAT refused ... console_format=19` and
`BREAKPOINT +0x344196`.

Run 92 (after the depth drop):

```text
pso=53  removed=0  break_344196=0  refused=0
D3D12-ALLOC stand-in console_format=86 host_format=28 ... delta=8355840
D3D12-RESOURCE depth target drops unordered access for the host
```

The `D3D12-ALLOC refused index=0` line is gone and the `+0x344196` breakpoint is
cleared. The next first failure is a title breakpoint at `+0x5707b8c`, after:

```text
D3D12-RESOURCE request va=0xfa2400000 dimension=3 width=2560 height=1440
  format=19 flags=0x4800002
D3D12-PAGE-POOL resource va=0xfa2400000 outside every registered pool -> E_INVALIDARG
```

`0xfa2400000` is exactly the end of the registered pool
(`base=0xe1c800000 bytes=6538919936 end=0xfa2400000`), so the placement is one
past the last byte. That boundary is the next target.

## `resource_at` address-0 confirmation

Run 87 (before the `resource_at` change) removed the device at an address-0
placed SRV that bound a committed resource. Runs 88, 89 and 92 show no such
binding: address-0 texture views create the resource from the 14-dword record,
and `removed=0`. The regression test
`a_committed_resource_is_not_found_by_a_zero_title_address` pins it: a committed
object (`title_address = 0`) is not returned for `resource_at(0)`, while a
placed object at `0x1234_5000` is still found.

## Tests (all 187 loader tests pass, clippy clean)

- `console_target_formats_have_explicit_stand_ins`
- `allocation_for_a_format_86_target_is_computed_from_the_stand_in`
- `a_format_86_target_view_carries_the_stand_in`
- `a_refused_target_names_the_format_and_its_stand_in`
- `a_depth_target_drops_unordered_access_for_the_host`
- `a_committed_resource_is_not_found_by_a_zero_title_address`

## Open records

- Placed-resource contents are still unfilled until first use.
- `#344 pitch_texels` stays queued; no `xg.rs` change until the title call site
  is checked.
- Next wall: the pool-end placement at `0xfa2400000` / title breakpoint
  `+0x5707b8c`; the depth colour twin if a UAV write to a depth target is
  reached.
