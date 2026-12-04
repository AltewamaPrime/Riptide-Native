command: cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; windows-gnu target; no GPU; no title; no Wine
result: The full SRV/UAV/RTV/DSV width matrix is documented and pinned by a named loader test; the RTAS row remains UNKNOWN at 5 words against the 6-word PC struct. Code-derived rows are labelled; observed rows are the buffer SRV/UAV runs.
title: Full console view-descriptor width and field table (#558)

# Full console view-descriptor width and field table (#558)

`docs/plans/console-view-descriptors.md` enumerates every SRV/UAV/RTV/DSV dimension
the loader maps: word width, union offset, field order, and whether the row is
observed or only code-derived. `console_view_width` equals `host_view_width` for all
of them; SRV's union starts at word 4 because of its padding word, the other three at
word 2.

```text
$ cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
    Checking riptide-loader v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.00s
```

The matrix is pinned by
`hle::d3d12_xs::tests::every_view_dimension_matches_the_documented_width` (runs in the
Windows loader tests together with the existing `offset_of!` buffer tests).

## Unknown shapes

- **SRV dimension 11 (raytracing acceleration structure) is UNKNOWN.** The loader
  copies 5 words; `D3D12_RAYTRACING_ACCELERATION_STRUCTURE_SRV` holds a 64-bit
  `Location`, which would make the PC union 6 words. No observed console record
  exists, so the code is unchanged and the table marks the row unknown.
- Dimensions with no console record (SRV cube/MSAA/1D/3D, UAV 1D/3D, RTV/DSV non-2D,
  and the UAV fall-through dimensions 6/7/9/10) are marked code-derived, not observed.

The observed rows remain the buffer SRV (`2026-12-03-native-buffer-srv-field-mapping.md`)
and buffer UAV (`2026-12-03-native-uav-descriptor-and-depth-wall.md`); no title data is
involved.
