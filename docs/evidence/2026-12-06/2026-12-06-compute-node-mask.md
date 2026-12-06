command: cargo test --locked -p riptide-render --bin native_pack a_compute_entry_is_stored_under_the_console_node_mask_and_found_by_lookup -- --nocapture
date: 2026-12-06
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the pack builder stores compute entries at the single-GPU console node mask 1 and keeps graphics at 0; the stage defaults are pinned; three synthetic compute entries resolve by native_pack_key at (Cs,1) and miss at 0, and a graphics entry resolves at (Vs,0); 26 native_pack tests pass, and workspace tests, fmt and clippy exit 0
title: Store compute pack entries under the queried node mask (#1060, claim #1063)

# Store compute pack entries under the queried node mask (#1060, claim #1063)

Run 519 missed 3,893 distinct compute keys while all 3,818 graphics keys
resolved. The pack's compute entries were keyed at `node_mask = 0`; the
runtime queried the same containers at `node_mask = 1`, and the mask is hashed
into every key by `native_pack_flags`
(`crates/riptide-render/src/roots.rs:17-23`). The builder was the wrong side:
a single-GPU console addresses node 0 with bit `1`, and `0` selects no node.
This change stores compute entries under 1 and leaves the graphics key
(`node_mask = 0`) untouched.

## File:line analysis

| Site | Value reaching `translated()` | Meaning |
| --- | --- | --- |
| `crates/riptide-loader/src/hle/d3d12_xs.rs:3007` | `head.node_mask` | Compute PSO submit. `head` is parsed at `:1905`, and `node_mask` is the console descriptor dword at `+24` (`:1912`). Run 519's missed compute keys carry 1. |
| `crates/riptide-loader/src/hle/shader.rs:218` | the caller's `node_mask` | The only route into `native_pack::translated()`; it does not alter the value. |
| `crates/riptide-loader/src/hle/d3d12_xs.rs:2686` | literal `0` | Graphics VS submit. Unchanged. |
| `crates/riptide-loader/src/hle/d3d12_xs.rs:2694` | literal `0` | Graphics PS submit. Unchanged. |
| `crates/riptide-loader/src/hle/d3d12_xs.rs:2473` | literal `0` | PSO86 translation probe, not the draw path. Unchanged. |
| `crates/riptide-render/src/bin/native_pack.rs:720` | `default_node_mask(stage)` | `--merge` now keys compute at 1; it previously hardcoded `(0, 0)` for every stage. |
| `crates/riptide-render/src/bin/native_pack.rs:791` | `key_node_mask(stage, node_mask)` | Single-container builder: an omitted or invalid (`0`) mask becomes the stage default; an explicit valid mask is preserved. |
| `crates/riptide-render/src/bin/native_pack.rs:635` | the explicit `node_mask` | `--fingerprint` is diagnostic and keeps the caller's key arguments (default 0); it is not a storage path. |

The issue cites `d3d12_xs.rs:3507` as the literal `1`. At this base
(`upstream/master` `1160a01`) that line is the research branch
`upstream/research/483-pso-gap` slot-67 compute path
(`native_pack::translated(container, 1, 0)`), not master. Master's compute
path is the descriptor passthrough at `:3007`, and the value for the missed
set is 1 there too; the reconciliation is the same.

## Console justification

An Xbox D3D12 node mask is a bitmask of adapter nodes. On a single-GPU title
node 0 is bit 0, so the console mask is `1`; `0` names no node and is not a
valid mask. The missed compute calls carry 1 (Run 519; PR #500's run 31 lists
2,682 unique Cs containers, all `node_mask=1`/`flags=0`). Graphics must stay
at `0`: the runtime has always derived graphics keys at literal 0 and all
3,818 run-519 graphics keys resolve there, so changing that would alter
graphics behaviour. `0` is the graphics key namespace, not a claim that 0 is
the console node mask.

## Fix

`default_node_mask` returns 1 for `Stage::Cs` and 0 for the graphics stages.
`key_node_mask` uses that default when the command line omits the mask or
passes 0 (the invalid console value), and keeps an explicit valid mask. The
single-pack and merge paths use it; `--fingerprint` remains a diagnostic that
derives with the caller's explicit key arguments. The key derivation, pack
format, fingerprint sidecar and descriptor path are unchanged.

Consequence: compute entries built by the old builder at `(0, 0)` must be
rebuilt at `(1, 0)`; graphics entries are byte-compatible with the old keys.
A compute lookup that still asks at 0 is asking under an invalid console
mask and now misses by design.

## TDD

The test first ran against the old policy (`default_node_mask` returned 0):

```text
thread 'tests::a_compute_entry_is_stored_under_the_console_node_mask_and_found_by_lookup' panicked at crates\riptide-render\src\bin\native_pack.rs:917:13:
assertion `left == right` failed: a single-GPU console compute PSO addresses node 0 with mask 1
  left: 0
 right: 1
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 24 filtered out
```

`the_stage_node_mask_defaults_are_pinned` pins the rule so a later swap cannot
silently break the compute lookups: `default_node_mask` is 1 for `Stage::Cs`
and 0 for `Stage::Vs`, `Stage::Ps` and `Stage::Ms`; `key_node_mask(stage, 0)`
returns the same values; `key_node_mask(stage, 1)` returns 1 for every stage.

After the policy change:

```text
running 1 test
COMPUTE-NODE-MASK container=0 mask=1 key=597bd569bfcdf6c4b32b41fcdea90982f7cdc5d2d63bb230ea9f7c97ce3b4f56 lookup=hit mask0=miss
COMPUTE-NODE-MASK container=1 mask=1 key=4a688379c90069170cf9ad46095089863dd5e3fd2582f4350d650670513fd393 lookup=hit mask0=miss
COMPUTE-NODE-MASK container=2 mask=1 key=423577fdc015559737b0c73b427cdd8f275a3ce2354d1d0147076a554e668550 lookup=hit mask0=miss
GRAPHICS-NODE-MASK container=0 mask=0 key=922d9441317018bc4f950520ed4067bad2cb7a9492817f23a142b631a225420a lookup=hit
test tests::a_compute_entry_is_stored_under_the_console_node_mask_and_found_by_lookup ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 24 filtered out
```

## Offline verification

The test is the offline rebuild: it stores three compute containers and one
graphics container with the builder's key policy, then derives the runtime
key with `native_pack_key` (the same function `translated()` calls at
`crates/riptide-loader/src/hle/native_pack.rs:191`) and looks it up with
`PackReader`. All three `(Cs, 1)` keys hit; the same containers at `(Cs, 0)`
miss; the `(Vs, 0)` key still hits. No capture, GPU or title run is needed to
prove the mask reconciliation. The containers are synthetic because no game
data is kept in this repository; translation itself is unchanged and a real
dump rebuild still needs the external dump set.

## Scope

Changed: `crates/riptide-render/src/bin/native_pack.rs` and this evidence
entry plus the generated `docs/evidence/INDEX.md`. No key-derivation, pack
format, fingerprint sidecar, descriptor path or graphics-path change.
