# Depth UAV skipped as a named deviation; no removal, run reaches 57 presents; new access-violation wall

**Run 225, 2026-12-03.** `tools/run-wall.py`, release runner `A71CB6FD...`,
`RIPTIDE_D3D12_REAL=1`, `RIPTIDE_DEVICE_REMOVED_PROBE=1`,
`RIPTIDE_PHASE_PROBE=1`, `RIPTIDE_LIST_TRACE=1`.

## The guard

`create_unordered_access_view` now refuses a UAV over the depth-53 stand-in:
`is_depth_resource` is true when the console record has the depth flag (`0x2`)
and either console format 53 or host format `D32_FLOAT` (40). The view writes a
null descriptor, increments `VIEWS_SKIPPED`, records the call, and returns
success. The named deviation is:

```text
D3D12-VIEW Device.CreateUnorderedAccessView skip: console depth format 53 has no
host-compatible UAV; null descriptor (named deviation)
D3D12-VIEW Device.CreateUnorderedAccessView skip: depth resource format=0x35
host=0x28 handle=0x33734f00 title_va=0xdb15a0000
```

`the_depth_stand_in_uav_is_skipped` covers the predicate (console 53 or host 40
with the depth flag; a colour UAV is not skipped). 236 tests pass.

## Run 225

- Depth-UAV skips: **312**.
- `skipped_views=4282`, `skipped_draws=0`, `draws=0`, `dispatches=47`.
- Presents: **57** (`D3D12-PRESENT accepted presents=57`).
- `first DEVICE-REMOVED: absent` — the removal is **gone**.

The process then exits with `0xC0000005` (access violation). The minidump's
exception stream: `thread=0x57a0 code=0xc0000005 addr=0x7ff96018e250
VCRUNTIME140.dll+0x1e250`, and the log's first-chance record is `info0=0x1`
(write) `info1=0x40` — a write to address `0x40`. This is a title-side null
dereference after the skipped UAV, not a host device removal. No draw was
recorded (`draws=0`), so no dependent draw was skipped; if a draw later depends
on the null UAV, the draw path must fail by name and increment `skipped_draws`.

## Wall state

- Depth UAV: handled as a named deviation; the host removal is cleared.
- New wall: access violation (write to 0x40) in `VCRUNTIME140.dll+0x1e250`
  after 57 presents.
- `PHASE-GUARD` hits = 0; slot-25 pipeline calls = 0.
- `#88` stays open. Zero-clear deviation, identity, pack/profile, slot pin,
  allocator fix, flag-1 deviation, `#52`, colour twin, placed contents, `#344`,
  `#447` and the debug-layer gap unchanged.
