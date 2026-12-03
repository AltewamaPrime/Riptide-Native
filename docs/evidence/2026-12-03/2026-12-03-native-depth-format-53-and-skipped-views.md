# Depth format 53 hosts as D32_FLOAT; its dependent views are skipped; no removal

**Run 188, 2026-12-03.**

## Format 53 has a host stand-in

The console depth format `53` is the typeless half of the reference's
`DEPTH_FORMATS` pair `(55, 53)`; it has no number-compatible host format. The
loader now hosts it as a **named stand-in**:

- resource and depth-stencil view: `D32_FLOAT` (40);
- shader view of the same depth bits: `R32_FLOAT` (41).

`host_resource_desc` maps `53 → 40` for a depth descriptor and
`host_view_format(53, 40, depth_view)` returns `40` for a DSV and `41` for an
SRV/UAV. The console clear value is **omitted** for this stand-in (it names the
typeless format); the resource starts `COMMON`. No clear-value conversion is
used.

## The dependent views are guarded and counted

A shader or depth view of the depth-53 stand-in still removed the device
(`0x887A0005`, reason `0x887A0001`). Both dependent views are now written as
**null descriptors** and counted:

```text
D3D12-VIEW Device.CreateShaderResourceView skip: console depth format 53 has no
host-compatible view; null descriptor (named deviation)
D3D12-STREAM after … skipped_views=6 skipped_draws=0
```

The resource itself is hosted; the dependent SRV/DSV do not reach the host. The
stream summary now reports `skipped_views` and `skipped_draws`.

## Result (run 188)

```text
presents=63  removed=0  draws=0  SetPipelineState=0  draw-capable=0
skipped_views=6  skipped_draws=0
Game State: Game Init, Frame 0
Game Environment: prod, Sandbox: RETAIL, TitleID: 7952987a
```

The device is **not removed**. The title still stops at the null resource
getter (`0xcc2834`); the next resource is:

```text
va=0xdaf7f0000 dimension=3 width=1024 height=4096 format=86 flags=0xc00001
D3D12-RESOURCE host committed create failed hr=0x80070057
RESOURCE-BACKING host CreateCommittedResource failed va=0xdaf7f0000 … -> E_NOTIMPL
```

That is the **format-86 render target** (the console 86 → host 28 colour
stand-in). Its console clear value is the same clear-format issue that was
reverted; per instruction the clear-value conversion is **not** retried. The
next gate is the format-86 render target and its dependent views/draws, not the
depth format.

## Rules kept

- No device removal in run 188; the dependent views are named and counted.
- The clear-value conversion and the `ALLOW_RENDER_TARGET` drop stay reverted.
- The identity values, pack/profile, slot pin, allocator fix, flag-1
  deviation, `#52`, colour twin, placed contents, `#344`, `#447` and the
  debug-layer gap are unchanged.
- No draw or readback was fabricated; `#88` stays open.
