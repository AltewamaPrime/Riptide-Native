# 0026: Port the native Xbox shader front end; translate offline, bind by contract

- Status: accepted 2026-12-03 by the maintainer's "next slice" direction; implemented in `crates/riptide-shader` (see `docs/STATUS.md:163`)
- Related: ADR 0001 item 5, #77, runs 102/104/105, #53 `40f2f9ed6d702c11`
- Reference: `public-v082` commit `70fb13bf0bedf783bb201e7460654ef67748e5af`
  (`crates/victory-shader`, GPL-3.0-or-later)

## Context

The 7-part PSO family is native, not DXIL. The `DXIL` part has no `BC C0 DE`;
its `XDAT` kind `0x0d` entry is `XBCH` (zlib) and inflates to an `FSSM` v`0x101`
program of GFX10 machine code. `prepare` now refuses that shape by name
(`PrepareError::Native`) and keeps #52 (`XBCH` + bitcode) on the bytecode path.

There is no container patch for a native program. The console compiler stripped
the portable bitcode, so the only way to a host PSO is a real GFX10 → DXIL front
end. ADR 0001 item 5 already sanctions reusing the reference shader front end and
DXIL emitter by porting focused modules, not by a Cargo dependency.

## Mapping pass

### Ported as `crates/riptide-shader` (new crate)

| reference | role |
|---|---|
| `victory-shader/src/dxbc.rs` | DXBC parts, `DXIL`/`ACCC`, container digest |
| `victory-shader/src/dxil.rs` | program header, stage, Xbox extras |
| `victory-shader/src/native.rs` | `XDAT` → `XBCH` (zlib) → `FSSM`; `NativeProgram { stage, wave64, vgprs, layout, used, io, code }`; `native_programs` at `:426` |
| `victory-shader/src/gfx10/` | GFX10 boundaries, encodings, operands, SP3 text |
| `victory-shader/src/ir.rs` | decoded program IR |
| `victory-shader/src/structure.rs` | control-flow structuring |
| `victory-shader/src/spill.rs` | scratch spill/refill analysis |
| `victory-shader/src/io.rs` | signatures from `ISG1`/`OSG1`/`PSG1` and stage records |
| `victory-shader/src/resource.rs` | used resources, root params, heap/table tracking |
| `victory-shader/src/fold.rs` | instruction folding |
| `victory-shader/src/emit/` | GFX10 → IR → DXIL SM 6.6 and the PC container |
| `victory-shader/src/emit/mod.rs:587` | `translate(container) -> HostShader` |
| `victory-shader/src/emit/mod.rs:612-650` | pipeline: parse → `native_programs` → `spill::build` → `structure::structure` → `resource::track` → `io::raise` → `emit` |
| `victory-shader/build.rs` | `VICTORY_SHADER_SOURCE_HASH` and switch list for the pack key |

The GPU-only `emit/host.rs`, the D3D12-gated test modules, the census/optimizer
bench side and `benches/` are **not** ported. The crate stays pure Rust
(`thiserror`, `zlib-rs`, `blake3`); it opens no device, no file and no pack.

### New in this repository

1. `crates/riptide-shader` wrapper surface: `translate` and the `HostShader`
   encoding used by the pack (below). The translation code itself is the port.
2. Translation settings fingerprint: the crate's source hash plus the
   translation-affecting switches (`loop_limit`, `helper_own`, host wave/floats,
   early-depth, group-sync, builder fences/bounds, shader opt, raw views). These
   join the pack key; they are not ambient state.
3. The translated **host root signature** builder and the PSO substitution in the
   loader (first slice: build and create; the bind remap follows).
4. The offline AOT entry that translates a native container and yields the
   `HostShader` encoding.

### Binding contract (ported as a specification, not as a GPU dependency)

`HostShader` (`emit/mod.rs:463-499`) declares:

- **User data** at `b0, space 0` (`USER_DATA_SPACE`): a 32-bit root-constants
  parameter of `user_data_dwords()` dwords. `HostShader.user_data` maps each
  console user-data dword `index` to the title root parameter `slot`, its
  `RootType` (`Constants`/`Descriptor`/`Table`/...) and the dword inside it.
- **Root CBV / SRV / UAV** at `b/t/u<slot>, space 1` (`ROOT_CBV_SPACE`):
  `HostShader.root_cbvs`, `root_srvs`, `root_uavs`. The reference builds these
  as root descriptors with `DATA_VOLATILE` (or a one-view table when bounded
  root SRVs are enabled); the default is root descriptors.
- **Static samplers** at `s<n>, space 0` (`SAMPLER_SPACE`), one per
  `HostShader.static_samplers` entry, in order.
- **Descriptor-heap indexing**: the root signature carries
  `D3D12_ROOT_SIGNATURE_FLAG_CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED` and
  `..._SAMPLER_HEAP_DIRECTLY_INDEXED`; `HostShader.root_indexed_views` names the
  computed heap indices the shader can select.
- Reference recipe: `victory-gpu/src/pipeline/host.rs:470-596` (parameters,
  ranges, samplers), `:1016-1061` (`root_signature`: version 1.1, flags, host
  serializer), `:616-652` (compute PSO). Console flags are already masked by our
  ADR 0025.

### Mapping to our root signature

Today the loader forwards the title's serialized root signature and the title's
object (ADR 0025). That object stays for every shader that is not translated
(#52 and the 53 accepted PSOs keep their exact path).

For a translated shader we do **not** reuse the title's blob. At
`CreateComputePipelineState` for that PSO we build a versioned (1.1) root
signature from its `HostShader`:

```text
param 0            b0, space 0  32-bit constants, user_data_dwords()
param 1..k         b/t/u<slot>, space 1  root descriptor (CBV/SRV/UAV)
static samplers    s<n>, space 0
flags              CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED | SAMPLER_HEAP_DIRECTLY_INDEXED
```

and pass that root signature to the PSO. The title's `SetComputeRootSignature`
object and its `SetComputeRoot*` values are **not** interpreted by the shader;
the next slice remaps them into the translated signature using
`HostShader.user_data` (title slot/dword → `b0` dword) and the root-descriptor
slots, and binds heap descriptors in the title's order. Until that remap lands,
the vertical slice proves PSO creation only and says so in its evidence.

### Mapping to our pack key

Our key is `riptide_pack::PipelineKey::derive(stage, source, flags)`
(`crates/riptide-pack/src/lib.rs:115-127`): BLAKE3 over
`"riptide-pack-key"`, the pack version, the stage, the source bytes and the
caller-canonical flags. No pack-format change:

- `stage` = `Stage::{Vs,Ps,Cs,Ms}` from `HwStage` (`Cs` for #53).
- `source` = the **console container bytes** (the exact blob the title submits),
  not the emitted DXIL. The same console shader therefore keys the same entry
  regardless of emitter refactors; the emitter identity lives in `flags`.
- `flags` = the PSO-canonical flags already used by the pack builder plus the
  translation fingerprint (`VICTORY_SHADER_SOURCE_HASH`, the translation
  settings listed above, and `loop_limit`). A translator change or a settings
  change produces a miss; it can never serve an old translation.
- The entry **blob** is the `HostShader` encoding: magic, stage, `dxil`, and the
  binding metadata (`user_data`, `samplers`, `static_samplers`, `root_cbvs`,
  `root_srvs`, `root_uavs`, `root_indexed_views`). The encoding is the
  reference's (`victory-gpu/src/shader_cache.rs:243-300`), so the binding
  contract travels with the DXIL. A pack entry is not just a DXBC blob.

### Offline and live rule

- **Offline (pack build):** every native container must translate. A
  `ShaderError` is a **build error**, named with the container digest and the
  failing instruction/construct; the pack is not written with a hole.
- **Live:** a native container that is absent from the pack or fails translation
  is counted (`native_miss` / `native_refused`) and refused by name; it is never
  silently skipped, and it never falls back to submitting the console blob.
  #52 and all bitcode containers keep their current path.
- The current `prepare` refusal stays until a translated module is proven on the
  device; the gate is not widened for the port.

## Vertical slice (acceptance)

One container only: **#53 `40f2f9ed6d702c11`** (1264 B, `node_mask=1`).

1. `riptide_shader::emit::translate` decodes it to IR and emits DXIL.
2. `riptide_verify::verify_with_psv0` accepts the emitted container, including
   the PSV0 ↔ `!dx.resources` cross-check.
3. A real `ID3D12Device` creates a compute PSO with the translated root
   signature and the emitted DXIL.
4. The 219 are not batched. #52 stays `Prepared::Unchanged` and green.
5. An unsupported instruction fails by name; no hand-written DXIL and no
   approximation for #53.

Only after this slice is green does the port get wired into `prepare` and the
pack build.

**Update (same day):** the slice is green. The remap lives in
`crates/riptide-render/src/roots.rs` and uses `HostShader.user_data` only; #53
dispatches on the RTX 5070 and writes a known 8x8 UAV (source/expected/readback
`1..64`, no device removal). The sample instruction's `unorm` bit is clear, so
the title's CBV holds the inverse dimensions (`1/8`), not a copy scale. See
`docs/evidence/2026-12-03/2026-12-03-native-shader-bind-and-dispatch.md`.
The pack path is now implemented: `encode_host_shader`/`decode_host_shader`,
the offline `native_pack` bin and the runtime lookup. The key includes
`cfg!(debug_assertions)`, so the pack and the loader must share a profile;
run 106 used the release pack (`0ecc2a?`) and reached `pso=54`, `removed=0`.
See `docs/evidence/2026-12-03/2026-12-03-native-pack-live.md`.

## Consequences

- The port is large (≈40k lines including tests) and GPL; `NOTICE` gets a
  file-level entry for every ported module, as ADR 0001 requires.
- The crate is deterministic given the container and the settings; tests that
  need console DXC or game captures stay out.
- The binding remap (title root signature/constants/descriptors → translated
  signature) is a separate slice; until it lands, translated PSOs are created
  but not dispatched.
- Open records unchanged: colour twin for depth-UAV, placed contents unfilled
  until first use, `#344 pitch_texels`. `+0xf2cc4b` stays unchased.
