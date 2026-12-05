# Glossary

The vocabulary used by the open backlog, the evidence files and the plan. Each entry has a one-sentence definition, the source that establishes it, and one issue, pull request or evidence file that uses it.

If the tree does not establish a meaning, the entry says **UNVERIFIED** instead of guessing.

## Runtime and loader

### HLE

**Definition.** High-level emulation is the loader's own implementation of the console platform DLL exports, replacing the console library with code in this repository.

**Source.** `crates/riptide-loader/src/hle/mod.rs:1-6`; `docs/ARCHITECTURE.md:43-45,63`. The acronym expansion is the standard one (Wikipedia, [High-level emulation](https://en.wikipedia.org/wiki/High-level_emulation), last edited 2026-11-28, accessed 2026-12-06).

**Example.** Issue #930, "docs(hle): add a registry for the env-gated HLE providers".

### QueryApiImpl / QAPI

**Definition.** `QueryApiImpl` is the console runtime export that returns one runtime area object for a provider GUID and interface IID; QAPI is the project's shorthand for the call and the provider/interface pair it looks up.

**Source.** `crates/riptide-loader/src/hle/xgameruntime.rs:1-15,144-159`; the signature claim at `crates/riptide-loader/src/bind.rs:206-210`.

**Example.** `docs/evidence/2026-12-02/2026-12-02-loader-live-4.md:47` records the title asking for five runtime areas through `QueryApiImpl`.

### HLE provider

**Definition.** An HLE provider is the module that answers one console API class with a COM-style object and method table instead of forwarding to a host or title export.

**Source.** `crates/riptide-loader/src/hle/mod.rs:1-6`; the provider shape in `docs/plans/gameinput-provider.md:1-9`.

**Example.** Issue #930, which asks for one registry row per env-gated provider.

### Stub

**Definition.** A stub is a loader export or method that resolves the title's call, logs it and returns a fixed failure or zero instead of implementing the behaviour.

**Source.** `crates/riptide-loader/src/hle/xgameruntime.rs:96-107` (the `missing` slot logs the area and returns `E_NOTIMPL`); `crates/riptide-loader/src/hle/gameinput.rs:3-7` (every input method returns a named failure).

**Example.** Issue #930 asks which slots of each provider are still stubs.

### Env gate

**Definition.** An env gate is a `RIPTIDE_*` environment variable that turns on an opt-in loader path; the accepted value is documented with the gate, since some check presence, some require `1`, and some take a path.

**Source.** `crates/riptide-loader/src/hle/native_pack.rs:20` (`RIPTIDE_NATIVE_PACK`, a path); `crates/riptide-loader/src/hle/d3d12_xs.rs:9` (`RIPTIDE_D3D12_REAL=1`).

**Example.** Issue #932 names the `RIPTIDE_XNETWORKING` gate and requires it to be documented as off by default.

### Vtable

**Definition.** A vtable is the array of function pointers that sits behind a COM-style object; the title calls a method by its slot index in that array.

**Source.** `crates/riptide-loader/src/hle/xgameruntime.rs:60-89` (the object's first word and the `Methods` table); `crates/riptide-loader/src/hle/gameinput.rs:26-43` (a 22-slot `VTable`).

**Example.** Issue #932 asks for the XNetworking provider's 21-slot vtable, slot by slot.

### IID / class GUID

**Definition.** An IID or class GUID is the 128-bit identifier that names the provider and interface pair a title passes to `QueryApiImpl`.

**Source.** `crates/riptide-loader/src/hle/xgameruntime.rs:28-36,88-89`.

**Example.** Issue #930 asks for each provider's class GUID and the interface it answers.

### XMem

**Definition.** XMem is the console memory ABI (`XMemAlloc`, `XMemVirtualAlloc`, map, free and the 64 KiB page rules) that the loader implements over host memory.

**Source.** `crates/riptide-loader/src/hle/xmem.rs:1-13`; the N1 contract in `docs/PLAN.md:55-88`.

**Example.** Issue #585 traces the title's `XMemVirtualAlloc` and `RegisterPagePool` use for the `0x283` pool.

### PSV0

**Definition.** PSV0 is the DXBC part that records pipeline-state validation metadata, including the stage, resource bindings and runtime-info version, so a shader can be checked against a pipeline state.

**Source.** `crates/riptide-dxbc/src/psv0.rs:1-6`; the runtime-info version table in `docs/plans/N3-container-contract.md:66-80`.

**Example.** Issue #454 requires per-shader verification with PSV0 in the batch translation.

### Native pack (.hsh)

**Definition.** The `.hsh` native pack is the content-addressed offline file that stores translated shader and pipeline blobs under pipeline keys, with a root hash and per-blob BLAKE3 hashes.

**Source.** `crates/riptide-pack/src/lib.rs:1-34`; `docs/ARCHITECTURE.md:68`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-native-pack-live.md:9-34` builds a pack offline and looks it up live.

## D3D12

### PSO

**Definition.** A pipeline state object is the D3D12 object that bundles the shaders, fixed-function state and root signature used together for a draw or dispatch.

**Source.** Microsoft, [Managing Graphics Pipeline State in Direct3D 12](https://learn.microsoft.com/en-us/windows/win32/direct3d12/managing-graphics-pipeline-state-in-direct3d-12), updated 2025-03-11, accessed 2026-12-06; `crates/riptide-render/src/pso.rs:1-6`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-native-pack-live.md:46-53` creates a compute PSO from a pack entry.

### RTV

**Definition.** A render target view is the descriptor that binds a resource as a render target for output-merger writes.

**Source.** Microsoft, [ID3D12Device::CreateRenderTargetView](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device-createrendertargetview), updated 2024-02-22, accessed 2026-12-06; `crates/riptide-loader/src/hle/d3d12_xs.rs:3806`, which maps the title's create call to the host method.

**Example.** `docs/evidence/2026-12-03/2026-12-03-native-clear-rtv-and-reset-wall.md:15` follows an RTV CPU handle into the host clear.

### DSV

**Definition.** A depth stencil view is the descriptor that binds a resource as the depth and stencil target.

**Source.** Microsoft, [ID3D12Device::CreateDepthStencilView](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/nf-d3d12-id3d12device-createdepthstencilview), updated 2024-02-22, accessed 2026-12-06; `crates/riptide-loader/src/hle/d3d12_xs.rs:3807`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-native-depth-format-53-and-skipped-views.md:15` selects the host format for a DSV.

### SRV

**Definition.** A shader resource view is the descriptor that binds a resource for reads by a shader.

**Source.** Microsoft, [D3D12_DESCRIPTOR_RANGE_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_descriptor_range_type), updated 2024-02-22, accessed 2026-12-06; `crates/riptide-render/src/pso/state.rs:54-62`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-compute-dispatch.md:12` binds a raw SRV at `t0`.

### CBV

**Definition.** A constant buffer view is the descriptor that binds a constant buffer to a shader.

**Source.** Microsoft, [D3D12_DESCRIPTOR_RANGE_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_descriptor_range_type), updated 2024-02-22, accessed 2026-12-06; `crates/riptide-render/src/pso/state.rs:54-62`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-cbv-translation.md:10` records that the CBV is translated rather than dropped.

### UAV

**Definition.** An unordered access view is the descriptor that binds a resource for unordered read and write access from a shader.

**Source.** Microsoft, [D3D12_DESCRIPTOR_RANGE_TYPE](https://learn.microsoft.com/en-us/windows/win32/api/d3d12/ne-d3d12-d3d12_descriptor_range_type), updated 2024-02-22, accessed 2026-12-06; `crates/riptide-render/src/pso/state.rs:54-62`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-compute-dispatch.md:12` binds a raw UAV at `u0` and reads it back at `:54`.

### Root signature

**Definition.** A root signature is the D3D12 description of the resources a shader stage can bind: root constants, root descriptors, descriptor tables and static samplers.

**Source.** Microsoft, [Using a Root Signature](https://learn.microsoft.com/en-us/windows/win32/direct3d12/using-a-root-signature), updated 2025-03-11, accessed 2026-12-06; `crates/riptide-render/src/pso/state.rs:5-11`.

**Example.** `docs/evidence/2026-12-04/2026-12-04-root-signature-census.md:4,22-26` reads an `RTS0` part and reports its version and parameter kinds.

### Descriptor table

**Definition.** A descriptor table is a contiguous range of descriptors in a shader-visible heap, bound as one root parameter.

**Source.** Microsoft, [Using a Root Signature](https://learn.microsoft.com/en-us/windows/win32/direct3d12/using-a-root-signature), updated 2025-03-11, accessed 2026-12-06; `crates/riptide-render/src/roots.rs:52-65`.

**Example.** `docs/evidence/2026-12-04/2026-12-04-gpu-descriptor-table-draw.md:4,9-14` draws through a real root descriptor table.

## Shaders and containers

### DXBC

**Definition.** DXBC is the DirectX shader container: a header with a digest and version, a part table, and parts such as `DXIL`, `PSV0`, `STAT` and `XDAT`.

**Source.** `crates/riptide-dxbc/src/lib.rs:1-4,29-42`; `docs/plans/N3-container-contract.md:13-27`.

**Example.** `docs/evidence/2026-12-02/2026-12-02-dxbc-parser.md:1,10` parses a DXBC container and reports its size and parts.

### DXIL

**Definition.** DXIL is DirectX Intermediate Language, the LLVM 3.7 bitcode (magic `BC C0 DE`) with DXIL metadata that DirectXShaderCompiler emits for shader model 6.

**Source.** `crates/riptide-dxil/src/lib.rs:1-6`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-native-shader-vertical-slice.md:31,43` emits a PC DXIL part from a native console program.

### FSSM

**Definition.** FSSM is the native console shader blob format, magic `FSSM` and version `0x101`, that wraps GFX10 machine code and its stage records.

**Source.** `crates/riptide-shader/src/native.rs:12-14`; `docs/decisions/0026-native-shader-front-end-port.md:10-13`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-pso-family-native-fssm.md:35-51` inflates an `XBCH` entry to an `FSSM` v`0x101` program.

### FSE

**Definition.** **UNVERIFIED.** The tree and the open backlog do not establish what FSE means.

**Source.** The term appears only in issue #990's term list; a case-insensitive whole-word search of the checkout finds no other occurrence.

**Example.** Issue #990 names the term but does not use it. Do not expand it without a source.

### Wave64

**Definition.** Wave64 is an AMD GFX10 wavefront of 64 lanes; the native program flag bit 5 selects wave32 when set and wave64 when clear.

**Source.** `crates/riptide-shader/src/native.rs:17-20`; `docs/wave64-folded.md:3-7`.

**Example.** Issue #736 tests an AMD wave64 profile against an NVIDIA wave32 profile.

### Shader container (kind-7 / v2)

**Definition.** A shader container is the DXBC wrapper around a shader's parts; the tree has a `kind-7` `XDAT` entry, a stripped program-header or metadata stub, and a PSV0 runtime-info V2 of 48 bytes, but the issue's `kind-7 / v2` pairing is **UNVERIFIED**.

**Source.** `crates/riptide-shader/src/native.rs:10-29,451-473`; `crates/riptide-shader/src/emit/container.rs:166`; `docs/plans/N3-container-contract.md:66-80`.

**Example.** `docs/evidence/2026-12-03/2026-12-03-pso-family-native-fssm.md:35-51` shows `entry 2 kind=0x07` in a console container.

**UNVERIFIED.** Issue #990 does not say whether `v2` means PSV0 runtime-info V2 or the outer DXBC version 2.0, which the host rejects (`docs/evidence/2026-12-04/2026-12-04-dxbc-psv0-host-mutations.md:163`). Both candidates are recorded; this entry does not choose one.

### PSO precompile

**Definition.** PSO precompile is the creation of pipeline state objects ahead of the frame that uses them, either in the title's startup pass or in the offline N3 pack, instead of compiling on first draw.

**Source.** `docs/PLAN.md:129-133`; `docs/evidence/2026-12-05/2026-12-05-steady-state-counters.md:20-22`.

**Example.** `docs/evidence/2026-12-05/2026-12-05-steady-state-counters.md:20` measures the mesh-PSO precompile as finite, finishing by about 90 s.

## Runs and evidence

### Capture

**Definition.** A capture is a recorded run, memory snapshot or shader and pipeline dump that is kept outside this repository and used as offline input.

**Source.** `docs/PLAN.md:141-146`; the capture-root and reference rules in `docs/plans/N4-reference-captures.md:6-26`.

**Example.** Issue #455 replays a captured translator frame as a reference experiment, not as the title's own frame.

### MESH-BIND

**Definition.** MESH-BIND is the run counter for binds of a mesh-shader (`Ms`) pipeline; zero means the title bound no mesh pipeline in that run.

**Source.** `docs/evidence/2026-12-05/2026-12-05-steady-state-counters.md:5,25`, which equates `MESH-BIND=0` with no `Ms` bind; the stage map is at `crates/riptide-loader/src/hle/d3d12_xs.rs:1836`.

**Example.** `docs/evidence/2026-12-05/2026-12-05-steady-state-counters.md:5` records `MESH-BIND=0` for the 300 s capture.

### Game State

**Definition.** Game State is the title's own crash-log line that names its current phase, for example `Game Init`, and the frame number.

**Source.** `tools/run-wall.py:27,97-99` treats the line as the gameplay marker; `docs/evidence/2026-12-03/2026-12-03-native-0x40-is-memset-alignment.md:129` quotes the title's output.

**Example.** `docs/evidence/2026-12-05/2026-12-05-steady-state-counters.md:5,25` records that Game State was absent from the 300 s capture.

### PresentX

**Definition.** PresentX is the console queue's present call, taking a plane count, a plane array and a parameters pointer, and it is distinct from DXGI `IDXGISwapChain::Present`.

**Source.** `docs/plans/N5-present-contract.md:16-30`.

**Example.** Issue #580 ties accepted PresentX frames to the shared present statistics.

## Project vocabulary

### N0-N6

**Definition.** N0 to N6 are the seven project milestones, from booting the title through the final memory and visual polish, and each one answers a single question with evidence.

**Source.** `docs/PLAN.md:32-229`.

**Example.** Issue #582 adds live GPU-local and peak-RSS telemetry for the N6 report.

### ADR

**Definition.** An ADR is an architecture decision record, a numbered file in `docs/decisions/` that states a decision, the alternatives and the evidence behind it.

**Source.** `docs/decisions/0000-template.md:1-31`; `README.md:146`.

**Example.** Issue #770 asks for ADR 0027 for the volatile-hop workaround.

### CI gate

**Definition.** A CI gate is a check that must pass before a change is accepted, such as the evidence-header check or the payload guard.

**Source.** `.github/workflows/ci.yml:31-77`.

**Example.** Issue #986 changes the evidence-header gate so that a new incomplete file fails while 187 legacy files stay on the allowlist.

### Claim

**Definition.** A claim is a GitHub issue labelled `claim` or titled `[claim] ...` that reserves a slice and its files to one owner before work starts.

**Source.** `PROCESS.md:20-37`; `CONTRIBUTING.md:60-84`.

**Example.** Issue #991 is the claim for this glossary.

### Evidence file

**Definition.** An evidence file is a dated Markdown note under `docs/evidence/` that carries the command, date, host and result fields for a run or offline check.

**Source.** `docs/evidence/README.md:6-28`.

**Example.** Issue #986 backfills the four required header fields in existing evidence files.
