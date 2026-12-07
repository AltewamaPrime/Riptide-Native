command: cargo test --locked -p riptide-loader d3d12
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the present readback and the plane probe now refuse a surface whose stride/size the fixed copy cannot represent, log the surface extent, stride and requested readback bytes before the copy, and log through a writer that cannot panic; a refused readback still records the present copy; 179 d3d12 tests and the 399-test riptide-loader suite pass, fmt, clippy, citation, anchor and payload checks are clean; the live RIPTIDE_PLANE_READBACK=1 confirmation is UNVERIFIED because this session did not launch the title
title: Stop the plane-readback panic after PRESENT (#1276, claim #1304)

# Stop the plane-readback panic after PRESENT (#1276, claim #1304)

`RIPTIDE_PLANE_READBACK=1` ended the first live run with:

```text
D3D12-PRESENT planes=1 ... plane_readback=0x...
CPP-THROW type=Some("rust_panic")
image=run.exe+0x2c33a8
```

The 2026-12-06 queue-04 run recorded the panic message behind that
`CPP-THROW`: `failed printing to stderr: Insufficient system resources ...
(os error 1450)` (`docs/evidence/2026-12-06/2026-12-06-title-rva-probe-and-queue.md:85`).
That is Rust's `eprintln!` failure panic: the readback path kept logging while
stderr was exhausted. The `CPP-THROW rust_panic` record is that unwind.

The same path had no sizing guard:

- The present readback computed `width * height * 4` and `width * 4`
  unconditionally. A surface whose host format is 8 bytes per texel, or whose
  row is not 256-byte aligned, records a `CopyTextureRegion` footprint D3D12
  cannot represent, so the readback is wrong and the diagnostic is noise.
- The plane probe always copied a fixed 64x64 region at pitch 512 from the
  requested surface and read the depth plane at a hardcoded 8-byte texel
  stride, regardless of the depth format or whether the surface was at least
  64x64.
- Every plane-probe log used `eprintln!`, which panics when the stderr write
  fails. A refused or failed probe also retried on later passes.

This change is diagnostics only: the `CopyResource` call, the present call and
the plane pass are unchanged. A refused readback now skips only the readback;
`present_readback_plan` returns a disabled plan with a 1-byte placeholder, and
the same present copy still runs. A valid 3840x2160 format-28 surface still
computes stride 15360 and 33,177,600 readback bytes, exactly as before.

## TDD

The helper was introduced with the old `width * 4` logic so the red run
exercised the production shape, not a test-only copy. The two present tests
then failed with the wrong layout:

```text
$ cargo test --locked -p riptide-loader present_readback_refuses
running 2 tests
test hle::d3d12_xs::tests::present_readback_refuses_a_surface_that_is_not_4_bytes_per_pixel ... FAILED
test hle::d3d12_xs::tests::present_readback_refuses_a_surface_stride_that_is_not_256_aligned ... FAILED

thread 'hle::d3d12_xs::tests::present_readback_refuses_a_surface_that_is_not_4_bytes_per_pixel' panicked:
the 8-byte host format must not be read as 4-byte RGBA: PresentReadbackLayout { width: 1920, height: 1080, stride: 7680, bytes: 8294400 }

thread 'hle::d3d12_xs::tests::present_readback_refuses_a_surface_stride_that_is_not_256_aligned' panicked:
3839 RGBA8 needs a padded stride, not width * 4: PresentReadbackLayout { width: 3839, height: 2160, stride: 15356, bytes: 33168960 }

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 394 filtered out
```

The plane-probe test first ran against the unguarded 64x64 geometry and
accepted a 32x32 surface:

```text
$ cargo test --locked -p riptide-loader plane_probe_refuses
test hle::d3d12_xs::tests::plane_probe_refuses_a_surface_smaller_than_the_readback_region ... FAILED

thread 'hle::d3d12_xs::tests::plane_probe_refuses_a_surface_smaller_than_the_readback_region' panicked:
a 32x32 surface cannot hold the fixed 64x64 probe: PlaneProbeLayout { side: 64, pitch: 512, surface_stride: 256, bytes: 32768 }

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 395 filtered out
```

The guard then made the same tests pass:

```text
$ cargo test --locked -p riptide-loader present_readback_refuses -- --nocapture
running 2 tests
D3D12-PRESENT readback surface width=3840 height=2160 format=28 stride=15360 requested=33177600
test hle::d3d12_xs::tests::present_readback_refuses_a_surface_stride_that_is_not_256_aligned ... ok
test hle::d3d12_xs::tests::present_readback_refuses_a_surface_that_is_not_4_bytes_per_pixel ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 395 filtered out
```

```text
$ cargo test --locked -p riptide-loader plane_probe -- --nocapture
running 3 tests
test hle::d3d12_xs::tests::plane_probe_depth_bpp_follows_the_dxgi_format ... ok
test hle::d3d12_xs::tests::plane_probe_offsets_follow_the_depth_and_twin_texel_size ... ok
test hle::d3d12_xs::tests::plane_probe_refuses_a_surface_smaller_than_the_readback_region ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 396 filtered out
```

```text
$ cargo test --locked -p riptide-loader a_refused_readback_plan -- --nocapture
running 1 test
D3D12-PRESENT readback surface width=3840 height=2160 format=67 stride=15360 requested=33177600
D3D12-PRESENT readback skipped: surface console_format=67 host_format=67 is not 4-byte RGBA; the present readback reads 4-byte texels (named; the present copy continues)
test hle::d3d12_xs::tests::a_refused_readback_plan_allocates_for_a_later_enable ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 398 filtered out
```

## Change

- `present_readback_layout` is the pure sizing helper. It rejects a zero
  extent, a host format that is not 4-byte RGBA (28 or 87), and a row that is
  not 256-byte aligned, with a named error; it uses checked arithmetic for the
  stride and byte count. It logs
  `D3D12-PRESENT readback surface width=... height=... format=... stride=...
  requested=...` once, before the first copy, and returns the host format the
  copy footprint must name.
- `present_readback_plan` separates that guard from the present copy: a
  refused surface logs `D3D12-PRESENT readback skipped: ... (named; the present
  copy continues)` and returns a disabled plan. The fallback allocation is the
  full 4-byte extent (`present_fallback_bytes`), so if the same present state
  later becomes enabled the cached buffers are large enough; a stored
  `readback_bytes` check refuses any plan that still exceeds the allocation.
  The `CopyResource` call below it runs either way; only the readback copies
  and reads are inside `if plan.enabled`.
- The readback plan and footprint use the resource actually copied
  (`source_desc`), resolved from the present source host pointer with
  `resource_by_host`; the present plane's descriptor still drives the swapchain
  state check and the `CopyResource`.
- `plane_probe_layout` rejects a surface smaller than the fixed 64x64 region
  and a row wider than the fixed 512-byte pitch. `prepare_plane_probe` logs
  `D3D12-TWIN plane probe readback surface=WxH depth_format=... depth_stride=...
  twin_format=... twin_stride=... side=... pitch=... requested=...` before the
  two copies, and refuses by name otherwise. The probe is armed before the
  attempt, so a refusal cannot retry and flood the log.
- `plane_probe_format_bpp` is the DXGI size of the depth copy format: 8 bytes
  for format 20 (`D32_FLOAT_S8X24_UINT`), 4 bytes for formats 45..47
  (`D24_UNORM_S8_UINT`). `plane_probe_offset` uses it instead of the hardcoded
  8; the twin uses 2 or 4 bytes.
- `readback_note` writes through `writeln!(stderr(), ...)` and ignores the
  result. Every present, readback, target, dump, frame-probe and plane-probe
  line in this path uses it, including the helpers `log_resource_identity`,
  `arm_post_draw_readback`, `flush_deferred_destroy`, `host_view_resource` and
  `host_resource_desc`, so a full stderr no longer turns a diagnostic into a
  Rust panic. The unaligned-stride error uses `checked_next_multiple_of` so its
  own message cannot overflow.
- The added lines shifted one `d3d12_xs.rs` citation in `docs/glossary.md`;
  it now points at the `ClearRenderTargetView` console slot-52 comment and the
  citation gate is clean.

## Gates

The live `RIPTIDE_PLANE_READBACK=1` confirmation is **UNVERIFIED**: this
session did not run the title (single title instance policy; no GPU workload).
The unit regression is the evidence. A live run still has to show the probe
logs an extent and does not panic.

```text
$ cargo test --locked -p riptide-loader d3d12
test result: ok. 179 passed; 0 failed; 0 ignored; 0 measured; 220 filtered out

$ cargo test --locked -p riptide-loader
test result: ok. 399 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.36s

$ python tools/citation-check.py
citation-check: checked 421 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 49 anchor link(s) in 411 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 4 path(s); 0 problem(s)
```
