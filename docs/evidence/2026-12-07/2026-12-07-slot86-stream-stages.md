command: cargo test --locked -p riptide-loader d3d12
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: synthetic fixtures parse the header, VS/PS/DS/HS/GS and MS/AS tag pairs from the slot-86 stream, kind 21 carries DepthBoundsTestEnable at +0x34, the pre-change fixtures failed red, and 170 d3d12 tests, the full loader and render suites, fmt, clippy, citation, anchor and payload checks pass; AS/HS/DS/GS translation and non-mesh depth bounds remain outside this parser slice
title: Parse every stage in the slot-86 pipeline stream (#1274, claim #1289)

# Parse every stage in the slot-86 pipeline stream (#1274, claim #1289)

`stream_pipeline` walked the fixed `0x2b0` slot-86 snapshot but only fed VS
(kind 1) and PS (kind 2) to the host. DS/HS/GS (kinds 3/4/5) were skipped, the
kind-21 depth/stencil payload was read as the 0x34 `DEPTH_STENCIL_DESC` (so
`DepthBoundsTestEnable` was lost), and an amplification shader was refused with
`E_NOTIMPL` before translation.

## Change

- The stream walk is now `parse_pipeline_stream`, a pure parse step that reads
  the 16-byte header, all seven stage slots, and the fixed-function subobjects
  into `ParsedPipelineStream`. It never dereferences the shader code or input
  layout pointers; `stream_pipeline` proves those readable before slicing them.
- Kinds 3/4/5 populate DS/HS/GS. Tags `0x18` (MS) and `0x17` (AS) populate the
  mesh/amplification stages, so the no-VS/MS `E_INVALIDARG` gate sees a mesh
  pipeline. AS without MS is rejected with `E_INVALIDARG`. When the pack
  provides the stage translation, AS is passed to the host pipeline-state
  stream subobject 24; the native pack still recognizes only VS/PS/CS/MS, so
  an MS+AS stream remains `E_NOTIMPL` until the pack builder grows AS/HS/DS/GS
  (outside this parser slice).
- `GraphicsPipelineDesc` gains `ds`, `hs`, `gs`, `as_` and
  `depth_bounds_test_enable`. The pack builder still fills them with `None` and
  `false`, so existing pack users and defaults are unchanged.
- The mesh host stream uses `DEPTH_STENCIL1` (subobject 21) and a standard
  56-byte `D3D12_DEPTH_STENCIL_DESC1`; the legacy graphics description forwards
  the new DS/HS/GS bytecodes. The legacy form has no depth-bounds field.
- The header token at `0x08` is still skipped: the root signature is rebuilt
  from the translated stages' reflection by `create_root_signature_many`, as
  before. No pack key, node-mask default or slot-86 creation policy changed.

## Offset correction for kind 21

The issue records `DepthBoundsTestEnable` at `+0x30`. That is not the
`D3D12_DEPTH_STENCIL_DESC1` layout: the 0x34 `D3D12_DEPTH_STENCIL_DESC` is
depth/write/func, stencil enable/masks, FrontFace, BackFace; DESC1 appends
`DepthBoundsTestEnable` at `+0x34` and is 0x38 bytes. The reference reads the
kind-21 payload as `D3D12_DEPTH_STENCIL_DESC1` in `pipeline/host.rs`
(`data.cast::<D3D12_DEPTH_STENCIL_DESC1>().read_unaligned()`), so this change
reads `+0x34` and asserts it at compile time. The public mirror used for the
check is `vix0e0e/VIctory-LITE`, `crates/victory-gpu/src/pipeline/host.rs`, at
commit `7b26ecb`, read 2026-12-07.

The previous `dump_pso86` printed the depth bounds from `word(60)` (payload
`+0x3c`), which is past the 0x38 structure. The diagnostic now prints
`word(0x34)` so it agrees with the parser.

## Limitations that stay outside this parser slice

An independent review found these boundaries; they are recorded rather than
silently claimed as done:

- AS/HS/DS/GS translation is pack-gated. The native stage set and pack builder
  still cover VS/PS/CS/MS only, so an MS+AS stream reaches the translator but
  returns `E_NOTIMPL` until that separate work lands. The fixtures therefore
  assert the parse only; the forwarding path is compiled but not exercised by
  these synthetic streams, and no `S_OK` is claimed.
- `register_pso` still carries only the primary stage, VS and MS into the
  binding metadata; DS/HS/GS/AS root user data is not yet registered for
  binding. The host PSO and its reflected root signature do include the new
  stages.
- `DepthBoundsTestEnable` is carried into the mesh pipeline-state stream. The
  non-mesh path still uses the legacy `D3D12_GRAPHICS_PIPELINE_STATE_DESC`,
  which has no depth-bounds field; switching that path to a pipeline-state
  stream is a creation-policy change and is out of scope here.

## TDD

The new fixtures were run against a parser step that only read kinds 1/2,
matching the gap the issue describes:

```text
$ cargo test --locked -p riptide-loader stream_ -- --nocapture
thread 'hle::d3d12_xs::tests::stream_all_graphics_stages_keep_their_code_and_size' panicked:
assertion `left == right` failed
  left: StreamShader { code: 0, size: 0 }
 right: StreamShader { code: 12288, size: 192 }
thread 'hle::d3d12_xs::tests::stream_depth_stencil_desc1_reads_depth_bounds_at_offset_0x30' panicked:
assertion `left == right` failed
  left: 7
 right: 5
thread 'hle::d3d12_xs::tests::stream_mesh_tags_are_accepted_as_ms_and_as' panicked:
assertion `left == right` failed
  left: StreamShader { code: 0, size: 0 }
 right: StreamShader { code: 12288, size: 80 }
test result: FAILED. 4 passed; 3 failed; 0 ignored; 0 measured; 383 filtered out
```

The depth fixture initially asserted the issue's `+0x30`; the reference check
above moved the assertion to the documented `+0x34`, and the final test is
`stream_depth_stencil_desc1_reads_depth_bounds_at_offset_0x34`.

A separate probe of the base end-to-end path showed the issue's
"tag `0x18`/`0x17` -> `E_INVALIDARG` today" is stale: commit `2f33f0fa` already
captured MS/AS into containers, then refused AS with `E_NOTIMPL`:

```text
$ cargo test --locked -p riptide-loader probe_stream_mesh_today -- --nocapture
D3D12-PSO graphics stream has an amplification shader; not translated yet
mesh hr=0x80004001
```

`0x80004001` is `E_NOTIMPL`, not `E_INVALIDARG`. The temporary probe was
removed before the commit; the committed red/green proof is the parse fixture
above.

After the implementation (final test name and +0x34 fixture):

```text
$ cargo test --locked -p riptide-loader stream_ -- --nocapture
test hle::d3d12_xs::tests::stream_all_graphics_stages_keep_their_code_and_size ... ok
test hle::d3d12_xs::tests::stream_depth_stencil_desc1_reads_depth_bounds_at_offset_0x34 ... ok
test hle::d3d12_xs::tests::stream_mesh_tags_are_parsed_as_ms_and_as ... ok
test hle::d3d12_xs::tests::stream_shader_pairing_reads_the_header_and_two_stages ... ok
test hle::d3d12_xs::tests::stream_ui_vs_world_rt_count_and_dsv ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 385 filtered out; finished in 0.00s
```

## Offline checks

```text
$ cargo test --locked -p riptide-loader d3d12
test result: ok. 170 passed; 0 failed; 0 ignored; 0 measured; 220 filtered out; finished in 0.22s
```

```text
$ cargo test --locked -p riptide-loader
test result: ok. 390 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
```

```text
$ cargo test --locked -p riptide-render
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out   (tests/pso.rs)
all riptide-render test binaries: 0 failed
```

```text
$ cargo fmt --all -- --check
fmt_exit=0
```

```text
$ cargo clippy --locked -p riptide-loader -p riptide-render --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.70s
```

```text
$ python tools/citation-check.py
citation-check: checked 418 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
```

```text
$ python tools/anchor-check.py
anchor-check: checked 47 anchor link(s) in 405 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
```

```text
$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 0 path(s); 0 problem(s)
```

## Scope

Changed: `crates/riptide-loader/src/hle/d3d12_xs.rs` (the parser, the stage
forwarding, the DESC1 read, and five synthetic fixtures),
`crates/riptide-render/src/pso.rs` (`GraphicsPipelineDesc` fields and the pack
builder's unchanged defaults), `crates/riptide-render/tests/pso.rs` (the
default fixture's new fields), `docs/live-runs.md` and `docs/glossary.md` (the
`D3D12-PSO` and `draws` citation line numbers moved with the code; the
glossary's `DRAW_CALLS`/handler sources were already stale at the old revision
and are corrected here), this entry and the generated
`docs/evidence/INDEX.md`. No game data, no live run, no slot-86 creation-policy
change, and no key-derivation change.
