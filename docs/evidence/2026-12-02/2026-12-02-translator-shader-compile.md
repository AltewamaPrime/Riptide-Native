command: static read of C:\Users\Nix\Desktop\VIctory-research\repos\foxhound-polish\crates\victory-shader (45 .rs), crates\victory-gpu\src\pipeline.rs, crates\victory-gpu\src\pipeline\*.rs, crates\victory-gpu\src\shader_cache.rs, crates\victory-pipeline, docs\findings.md, docs\architecture.md, public-v082\docs\asset-policy.md; no game launched, no GPU work
date: 2026-12-02
host: Windows x64 (read-only source analysis)
result: The translator has a complete console-container to DXIL front end with a per-shader content-addressed cache, plus a D3D12 pipeline library, but no pack format, no offline PSO/root-signature artifact and host-dependent emission; N3 can reuse the front end and must add pack, dedup and PSO layers.

# Translator shader-compile mapping (for N3)

Scope: what `victory-shader` translates, how it is keyed, what is already
cached, and what an ahead-of-time `.hsh` / PSO pack must add. All paths are
relative to `C:\Users\Nix\Desktop\VIctory-research\repos\foxhound-polish`.

## 1. How a title shader is identified

Identity is the **console container bytes**, not an address or a title name.

- `victory-gpu` interns containers in one map keyed by the full BLAKE3 of the
  bytes: `pipeline.rs:104-124` (`blake3::hash(bytes)` at 105, map at 78,
  `hash: full.to_hex()[..16]` for logs at 115).
- The console container also carries a 16-byte header digest at `+4`
  (`victory-shader/src/dxbc.rs:4-6`, field at 60-61, read at 77). It is used
  only for special-casing inside the translator (water tile-list rewrite,
  `emit/mod.rs:554`), never as the cache key.
- On-disk translation key: BLAKE3 over
  `"shader.dxil" || 0 || u32(1) || build_fingerprint[32] || container`
  (`shader_cache.rs:183`; converter id/version at 162-169; key framing at
  `victory-pipeline/src/cache.rs:15-22`). The 32-byte `build` is the BLAKE3 of
  the translator sources (`victory-gpu/build.rs:18-44`) plus the `VICTORY_*`
  switches, loop limit, group sync, opt passes and probed host settings
  (`shader_cache.rs:46-122`).
- Host pipeline library name: BLAKE3 over `kind || root signature blob ||
  DXIL code(s) || graphics-state text`, first 32 hex chars
  (`pipeline/library.rs:577-599`); the state text is
  `GraphicsState::describe()` (`pipeline/host.rs:249-278`).
- Title pipeline key (early-start list): BLAKE3 over stage+shader hash and the
  graphics state (`pipeline/make.rs:131-155`).

So there are four distinct hashes: console digest (16 B, unused for caching),
container BLAKE3 (in-memory identity), translation cache key (translator +
host + container), and pipeline-library name (root sig + DXIL + state).

## 2. Translation and emission pipeline

Entry point and structure are documented as the stable contract at
`emit/mod.rs:57-62`; the types and binding scheme are what pipeline creation
builds on.

1. `Container::parse` reads the DXBC part table (`dxbc.rs:60-116`).
2. Take the `DXIL` part, else `ACCC` (`emit/mod.rs:535-541`;
   `pipeline.rs:204-208`).
3. `native_programs` decodes the console program records: `XDAT`/`FSSM`
   blobs per hardware stage (`native.rs:426-449`, stage slots 84-91) or the
   FSPX form of `ACCC` (`native.rs:451-474+`). Output `NativeProgram`:
   stage, wave64, VGPR bound, root-parameter layout, used resources, stage
   I/O, GFX10 code (`native.rs:163-177`).
4. Pick one program: `Vs | Ps | Cs | Ms` (`emit/mod.rs:541-552`).
5. `spill::build` → SSA IR (`emit/mod.rs:565`), `structure::structure`
   removes EXEC (`568`), `resource::track` maps every descriptor/address to a
   root parameter (`569`; `resource.rs:1-13,204-210`), `io::raise` raises
   stage I/O (`570`; `io.rs:195-245`).
6. `emit` (`emit/mod.rs:576-583`) lowers to an LLVM 3.7 DXIL module written by
   a hand-rolled bitcode writer (`emit/bitcode.rs:1-6`), then wraps it:
   `SFI0`, `ISG1`, `OSG1`, optional `PSG1`, `PSV0`, `HASH`, `DXIL`
   (`emit/shader.rs:934-962`), and computes the container MD5-style digest
   into bytes 4..20 (`emit/container.rs:309-338`).
7. GPU-side wrapper: `shader_cache::host_shader` (cache lookup + translate,
   `shader_cache.rs:143-153`) and `Shader::translated` (once per container,
   `pipeline.rs:148-185`).

Stable public functions: `emit::translate` (`emit/mod.rs:523`),
`emit::emit` (576, reusable when earlier stages already ran),
`victory_shader::native_programs`, `dxbc::Container`, and the `HostShader`
type (`emit/mod.rs:463-499`). Retry forms are internal: first-half pairs
(524-529), wave64 folded/local forms (600+). `translate` emits one host
program per container, choosing the first supported program; it is not a
multi-stage compiler.

## 3. Existing on-disk cache / pipeline library

Yes, three artifacts exist.

**a) Per-shader translation cache.** Format `VSH1`, a flat little-endian
encoding of `HostShader`: stage, DXIL bytes, user-data mapping, immediate
sampler words, decoded static samplers, root CBV/SRV/UAV slots and
root-indexed views (`shader_cache.rs:209-301`; decoder 303-379). It is a
content-addressed `victory-pipeline::Cache` file at `<root>/<2 hex>/<rest>`
(`cache.rs:44-47`), written via temp-file + rename (`50-72`), and refuses a
root inside the repo (`36-41`). Key and invalidation are as in §1: any change
to translator sources or the listed switches/host settings changes every key;
a damaged or older entry is deleted and re-translated
(`shader_cache.rs:188-207`); failures are not stored (443-446). Root is
`cache_dir/shaders` (`apps/victory/src/run.rs:207`).

**b) Host pipeline library.** A real `ID3D12PipelineLibrary1`, serialized to
`host-pipelines.bin` and memory-mapped (`pipeline/library.rs:26-48,485`,
open/reject at 509-537, save at 699-807). Entries are named by the BLAKE3 in
§1 (`577-599`); `StorePipeline`/`Load*Pipeline` at 603-656. Invalidation:
the host rejects a blob made by another adapter or driver and an empty
library starts (8-9, 518-537); because the name includes the emitted DXIL, a
changed translation produces new names rather than a hit. Pipelines with
static samplers are deliberately **not** put in the library because the
driver's sampler-table slots differ between processes
(`263-307`). Side files: `host-pipelines.next`, `early-pipelines.txt`,
`slow-pipelines.txt` (`485-492`).

**c) Pipeline book (opt-in).** `known-shaders.bin` (stage, BLAKE3, length,
container) and `known-pipelines.bin` (16-byte key, shader refs, graphics
state) are append-only records of title-created pipelines, used by
`victory warm` to make host pipelines ahead of a run
(`pipeline/known.rs:1-19,93-125,204-253`; `apps/victory/src/warm.rs:1`).
`known::fingerprint` = translator + driver + sampler order (202-212). This is
a replay log, not a pack. There is no `.hsh` (no match in the workspace), no
pack index, and no portable artifact; the D3D12 library blob is explicitly
host/driver-bound.

## 4. What runtime needs that an AOT pack would move offline

- **Binding metadata** for the root signature: user-data dword→root-param
  map, immediate samplers as static samplers, root CBV/SRV/UAV slots, and
  root-indexed views (`emit/mod.rs:7-62,463-485`). `HostPipeline::new` turns
  these into `D3D12_ROOT_PARAMETER1`s and static sampler descs
  (`pipeline/host.rs:470-602`), then serializes the root signature
  (`1015-1058`). The serialized blob is produced today but not persisted.
- **Graphics state**, taken from the title's creation call (stream
  subobjects): blend, sample mask, rasterizer, depth/stencil, input layout,
  strip cut, topology, RTV formats, DSV format, sample desc
  (`pipeline/host.rs:20-36,170-245`). It is part of the pipeline name and
  cannot be derived from shader bytes (`pipeline/make.rs:138`).
- **PSO descriptions**: compute (`host.rs:616-629`), classic graphics
  (`720-751`), pipeline-state stream for depth bounds (`855-936`), mesh
  stream (`949-1013`). These are built inline at creation and never
  serialized.
- **Device capability probes** that change the desc or the translation: mesh
  support (`449-451`), anisotropic-point-mip (`457-468`), depth-bounds
  (`656-670`), bounded root SRVs (`353-356`); translator-side: widest wave,
  view-heap limit, raw views, loop limit, early depth, opt passes
  (`emit/mod.rs:411-432`; `shader_cache.rs:46-122`).
- **Draw-side plan**: used resources, `TablePlan`, root-indexed views and
  compute thread group (`pipeline.rs:128-142,209-236`). Rectangle pipelines
  additionally need a synthesized GS from the VS+PS pair at creation
  (`host.rs:711-719`; `emit/rect.rs:1-37`), a pipeline-level product.

## 5. Shader classes handled

| class | status |
|---|---|
| VS, PS | translated (`emit/mod.rs:541-552`; I/O `io.rs:213-229`) |
| CS | translated, keeps console group size / wave size (`emit/mod.rs:1-5`; `io.rs:230-244`) |
| MS (mesh) | translated; mesh pipeline stream (`emit/mod.rs:63-75`; `host.rs:949-1013`) |
| GS | **not** translated from the title; only our rectangle-list GS is synthesized (`rect.rs:1-37`; `host.rs:711-719`) |
| HS/DS (tessellation) | **not** translated: `HostPipeline::new` refuses every stage except vertex/pixel/mesh/compute (`host.rs:426-435`; `pipeline.rs:12-16`) |
| AS (amplification) | stage name is recognized in stream parsing (`pipeline.rs:721-731`) but there is no `HwStage::As` and `translate` refuses it (`emit/mod.rs:546-552`) |

Console `Ls/Hs/Es/Gs` records are parsed by `native_programs`
(`native.rs:84-91`) but `io::raise` has no arms for them
(`io.rs:199-245`), so parsing them is not support.

## 6. Reusable vs new for N3

**Reusable as-is (pure Rust, no translator runtime needed):**
- Container/front end: `dxbc.rs`, `dxil.rs`, `native.rs` (`XDAT/FSSM/FSPX`,
  root layout, stage I/O). `native.rs` also parses stages the emitter does not
  lower, useful for classification.
- IR/analysis: `ir.rs`, `structure.rs`, `resource.rs`, `spill.rs`, `io.rs`,
  `fold.rs`, `bvh.rs`.
- DXIL emission: `emit/bitcode*`, `emit/shader.rs`, `emit/container.rs`,
  `emit/sampler.rs`, `emit/rect.rs`.
- Cache plumbing: `victory-pipeline`'s `Converter` + content-addressed
  `Cache` (`victory-pipeline/src/lib.rs:1-22`, `cache.rs`), and the naming
  hash (`pipeline/library.rs:577-599`).
- Warm/record schema: `known.rs`'s serialization of shader refs and
  `GraphicsState` (`known.rs:331+`), as a starting point for pack records.
- Optional validation: `dxil.dll` validator wrapper
  (`emit/validator.rs:1-6,164-190`) and host PSO checks (`emit/host.rs:1-2`).

**Must be new:**
- `.hsh` pack container, index and versioning: no existing format or reader.
- Pack-level content addressing and dedup: today dedup is a path per key plus
  an in-memory `HashMap` (`pipeline.rs:104-124`); `known-shaders.bin` dedups
  only identical containers (`known.rs:110`). No chunk/PSO/root-signature
  dedup exists.
- Offline root-signature and PSO serialization: root blob is built and thrown
  away (`host.rs:1020-1058`); PSO descs are local structs (`616,720,855,878,
  949`) built from runtime state.
- Portability key: pack must be keyed by translator fingerprint **and** GPU
  capability set, because emission depends on host facts and env switches
  (`emit/mod.rs:411-432`).
- Per-title coverage probing: the pack builder must get the containers the
  title passes at creation (`docs/architecture.md:24-26`); `victory translate`
  only scans files as a warm-up (`apps/victory/src/translate.rs:396-399`).
- Pack validation/rejection policy: the D3D12 library blob cannot be shipped
  across adapters/drivers (`library.rs:8-9,518-537`), so a pack either stores
  DXIL + descs and compiles locally, or stores a per-machine library blob.

## 7. Licensing and coupling

- `victory-shader` depends only on `thiserror`, `zlib-rs`, `blake3`; `windows`
  is optional/feature-gated (`crates/victory-shader/Cargo.toml:10-33`).
  Workspace licence is GPL-3.0-or-later, `publish = false`
  (`Cargo.toml:11-12`); riptide-native ships GPLv3 (`LICENSE`), so code reuse
  is licence-compatible.
- It is not a generic DXBC→DXIL compiler. It assumes the console ABI: root
  parameters arrive in user SGPRs, user data at `b0 space 0`, descriptors
  through SM 6.6 heaps, root CBV/SRV/UAV at the title's root-parameter
  indices (`emit/mod.rs:7-62`; `resource.rs:1-13`). Any non-title DXIL input
  is out of scope.
- It probes the running host during cache keying
  (`shader_cache.rs:49`, `emit::host_settings`), and switches are read from
  process env (`emit/mod.rs:411-432`). Offline emission must pin these per
  target GPU or the pack is silently wrong.
- PSO/library pieces are Windows/D3D12-only (`pipeline/host.rs`,
  `pipeline/library.rs` use `windows`; `shader_cache.rs` is `#[cfg(windows)]`
  in `victory-gpu`). A pack builder that wants PSOs needs a live D3D12 device
  on the user's machine.
- Fingerprint duplication: `shader_cache.rs:46-122` re-derives what
  `emit::translation_fingerprint` already defines (`emit/mod.rs:411-432`).
  N3 should consume one canonical fingerprint, not both.
- Asset policy: translations are derived game data and must stay outside the
  repository, under `cache_dir` (`victory-pipeline/src/lib.rs:1-10`;
  `public-v082/docs/asset-policy.md:3,11-15,37-41`). A `.hsh` pack must be
  generated locally from the user's files and never committed or shipped.

## Reuse table

| component | file:line | reusable for N3 | coupling / risk |
|---|---|---|---|
| DXBC container parse/build | `victory-shader/src/dxbc.rs:60-116,141` | yes, front end | none; format-level only |
| DXIL/XDAT/FSSM/FSPX decode | `native.rs:426-474` | yes, front end | console record layout is observed, not documented |
| SSA IR + EXEC removal | `ir.rs`, `structure.rs:1` | yes | large, test-covered; depends on GFX10 decode |
| Descriptor/root tracing | `resource.rs:204-381` | yes | assumes title root layout in `NativeProgram` |
| Stage I/O raising | `io.rs:195-245` | yes for VS/PS/CS/MS | no HS/DS/GS arms |
| DXIL bitcode emit | `emit/bitcode.rs:1-6`, `emit/shader.rs:934-962` | yes | hand-written LLVM 3.7 writer; SM 6.6 |
| Container hash | `emit/container.rs:309-338` | yes | MD5 variant, must match D3D12 |
| `HostShader` binding model | `emit/mod.rs:463-499` | yes, core of a pack record | includes our synthetic slots/spaces |
| Translation cache | `shader_cache.rs:133-379`; `victory-pipeline/src/cache.rs` | yes, pattern and encoding | `VSH1` is per-shader only; key includes host facts |
| Pipeline library | `pipeline/library.rs:577-807` | naming/dedup pattern only | D3D12 blob is adapter/driver-bound, ~1.3 GB |
| Graphics state schema | `pipeline/host.rs:22-36,249-278`; `known.rs:331+` | yes, pack record schema | Windows structs; needs portable encoding |
| Root signature build | `pipeline/host.rs:1015-1058` | yes, but persist the blob | device-dependent static sampler ordering |
| PSO descs | `pipeline/host.rs:616,720,855,878,949` | logic reusable; serialization new | needs runtime graphics state |
| Rectangle GS | `emit/rect.rs:1-37` | yes | per-pipeline VS+PS product |
| DXIL validation | `emit/validator.rs:1-6,164` | yes, pack gate | needs `dxil.dll` on the build machine |
| Warm/replay | `known.rs:93-253`; `apps/victory/src/warm.rs` | partial | file-scan replay, not creation-time interception |

## What is UNVERIFIED

- Whether the emitted DXIL is accepted by the D3D12 validator for every class;
  no validator or GPU run was made here (only source read). `emit/validator.rs`
  exists but was not executed.
- Whether `ID3D12PipelineLibrary` serialization is portable between two
  machines with the same GPU and driver; the docs only state that the host
  rejects another adapter/driver (`library.rs:8-9`), not that a same-GPU blob
  loads.
- The real warm library size for this title (comments cite 1.3-1.5 GB); it
  was not measured here.
- Whether all shaders N3 needs are reachable offline. Translation happens at
  pipeline creation from bytes the title passes, "wherever it loaded them
  from" (`docs/architecture.md:24-26`); a pack builder needs either creation
  interception or a container census, and neither was measured.
- Whether GTA VI uses HS/DS/GS/AS pipelines that the translator currently
  refuses. No census was run.
- Completeness of the host/switch fingerprint: `shader_cache.rs:46-122` lists
  switches by hand; a newly added switch that is not listed would let a stale
  translation be served.
- The exact PSO subobject set the title uses for mesh and stream pipelines;
  only the test layout at `pipeline.rs:917-951` was read.
- Whether an offline pack can be produced without a live D3D12 device: the
  root signature needs `D3D12SerializeVersionedRootSignature`
  (`host.rs:1045`), so at least that call needs a Windows D3D12 runtime.
