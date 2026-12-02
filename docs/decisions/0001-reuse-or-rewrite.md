# 0001: Reuse the loader and data machinery; rewrite the graphics path

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Supersedes: -

## Context

The Riptide translator already runs the title's original x86-64 code natively and
intercepts its D3D12 calls. The loader's own doc says so: it prepares a lightly
patched copy of the image so the Windows loader maps it, binds imports itself, then
runs TLS callbacks and the entry point on a thread with the image's stack size
(`foxhound-polish/crates/victory-loader/src/lib.rs:1-18`). The architecture diagram
puts `victory-loader` under the title code and `victory-hle`/`victory-gpu` between the
title and host D3D12 (`public-v082/docs/architecture.md:12-21`). So N0 is a port of
proven code, not a research question.

The reason this project exists is the other half. At the translator layer the frame is
CPU-bound: 13.9 us of descriptor-table work per draw, 8.2 us of it view resolution,
6,800 draws a frame, 55.8 ms a frame of view resolution alone
(`public-v082/docs/riptide-hard-roads.md:10-25`). The translator rebuilds tables whose
format it does not own, per draw, because it mirrors a console descriptor set into a
host heap (`:57-71`). That is architectural, not a missing cache: 9,167 tables for
~5,800 draws, almost nothing repeating (`:44-52`).

The data we can start from is real: a 2.31 GiB dump of 37 arenas plus a 36,025-entry
page directory, a gate that extracted 2,327,588 triangles from 1,395 rehydrated static
BLAS with 0 mismatches on 15,000 rays (`public-v082/docs/rt-m0-gate.md:21-33`,
`:196-236`), and the reference node test in
`foxhound-polish/crates/victory-shader/src/bvh.rs`. This session independently
verified three page-directory mappings and the header at `0xcc7b80100`
(`docs/evidence/2026-12-02/2026-12-02-dump-map-check.md`).

Licensing is compatible: the reference workspace is `license = "GPL-3.0-or-later"`
(`foxhound-polish/Cargo.toml`, `[workspace.package]`), and the fork's parent is
unaffected by the 2026-12-01 DMCA; the blocked repositories are named in
`riptide-hard-roads.md:178-184`. We will reuse GPL code, so this project stays
GPL-3.0-or-later. No blocked repository is a source.

## Decision

**Port the proven non-graphics machinery into this repository; write the graphics
path new.**

Specifically:

1. **Reuse by porting, not by dependency.** Copy the focused modules into `crates/`
   with file-level attribution in `NOTICE`, under GPL-3.0-or-later. Do not take a
   Cargo dependency on the translator workspace: its graphics types are exactly what
   we replace, it keeps moving, and a dependency would prevent us from deleting the
   per-call path.
2. **Reuse the loader stack**: `victory-pe` (PE32+ and import-library analysis) and
   `victory-loader` (prepare, map, bind, TLS, entry, crash reporting).
3. **Reuse the non-graphics HLE surface** needed to boot: files, threads, timing,
   xgameruntime offline answers. Do not reuse the graphics HLE; it is the boundary we
   are replacing.
4. **Reuse the texture-layout knowledge** in `victory-formats/src/texture.rs` (tiled
   memory to linear rows, swizzle modes, micro-tile patterns,
   `victory-formats/src/texture.rs:3-16`). Detiling is identical work in either
   architecture.
5. **Reuse the shader front end and DXIL emitter** from `victory-shader`, and the
   content-addressed cache / pipeline-library model from
   `victory-gpu/src/shader_cache.rs:1-11` and `victory-gpu/src/pipeline/library.rs:1-40`.
   N3 changes the key and makes the pack the only path; it does not reinvent DXIL
   emission.
6. **Reuse the replay memory-snapshot machinery**, not the D3D12 call log. The
   translator records host calls (`victory-gpu/src/replay/record.rs:2036-2042` records
   `Cmd::Dispatch`) and replays them; N4 needs an IR of the title's commands and our
   own execution, but the snapshot/restore and divergence tooling is reusable.
7. **Write new**: the command IR and native execution, the native resource/descriptor/
   PSO renderer, the continuing page allocator policy, ring heap placement, the
   `.hsh` AOT pack, the live swapchain, and the per-frame scheduling that replaces the
   translator's deferred list translation.

The dividing line is ownership: **if the translator only mirrors it, we own it; if it
is the translator's per-call adaptation, we replace it.**

## Alternatives considered

| alternative | why not |
|---|---|
| Keep optimizing the translator | The measured wall is the per-draw table build (`riptide-hard-roads.md:10-25`); every cheap switch is exhausted (brief; to be re-measured here). It cannot stop building tables it does not own. |
| Depend on the translator crates | Couples us to the types we are deleting, to its release cadence, and to its HLE/graphics split. A port keeps the boundary explicit. |
| Rewrite the loader too | The loader is orthogonal, proven on this title, and full of Windows edge cases (TLS slot 0, sibling DLLs, stacks, crash unwinding). Rewriting adds risk with no measured gain. |
| Start with a raw console packet (PM4) decoder | No such decoder exists in the reference tree (`grep` for command-stream/PM4 found only audio packet code), and the D3D12 API boundary is available today and is what the translator proves. Keep it as a possible second front end, not the first. |
| Reuse the translator's descriptor-table builder | It is the 13.9 us/draw hot spot. Reproducing it reproduces the wall. |

## Evidence

| claim | source |
|---|---|
| Loader runs the title's x86-64 natively and binds imports | `foxhound-polish/crates/victory-loader/src/lib.rs:1-18` |
| Translator sits between title D3D12 and host D3D12 | `public-v082/docs/architecture.md:12-21` |
| Per-draw descriptor cost and draw count | `public-v082/docs/riptide-hard-roads.md:10-25` |
| Table census kills dedup | `public-v082/docs/riptide-hard-roads.md:44-52` |
| Dump page-directory format and three verified mappings | `public-v082/docs/rt-m0-gate.md:49-76`; `docs/evidence/2026-12-02/2026-12-02-dump-map-check.md` |
| 1,395 static BLAS / 2,327,588 triangles / 0 mismatches | `public-v082/docs/rt-m0-gate.md:21-33`, `:196-236` |
| Detiling code and swizzle coverage | `foxhound-polish/crates/victory-formats/src/texture.rs:3-16` |
| Shader cache and pipeline library already exist | `foxhound-polish/crates/victory-gpu/src/shader_cache.rs:1-11`; `.../pipeline/library.rs:1-40` |
| Replay records host commands | `foxhound-polish/crates/victory-gpu/src/replay/record.rs:2036-2042` |
| Reference workspace is GPL-3.0-or-later | `foxhound-polish/Cargo.toml`, `[workspace.package]` |
| Blocked repositories are not our parent | `public-v082/docs/riptide-hard-roads.md:178-184` |

## Follow-up

- N0: port `victory-pe` + `victory-loader` and the minimal HLE, boot to the first
  graphics call.
- N1: implement the page directory and allocator from the dump, not from the
  translator's copy policy.
- N3: confirm whether the existing `PipelineLibrary` path can be keyed by console
  shader + PSO identity, or must be wrapped; that is a separate ADR.
- Add `NOTICE` with the exact upstream paths and commits for every ported file.
- Revisit this decision if a raw command-stream source becomes available and removes
  the D3D12 API boundary; that would change N4's front end, not N0-N2.
