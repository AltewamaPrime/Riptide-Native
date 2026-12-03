# Native front end: #53 translated, verified, and accepted by a real PSO

**Run:** offline vertical slice, 2026-12-03, ADR 0026.
**Input:** `%TEMP%\opencode\riptide-psodump-102\40f2f9ed6d702c11.bin`
(run-102 dump; local only, not committed).
**Device:** NVIDIA GeForce RTX 5070 (10de:2f04), real D3D12 device.
No game data in the repository; no crash dump retained or uploaded.

## Port

`crates/riptide-shader` is the reference `victory-shader` front end at
`70fb13bf0bedf783bb201e7460654ef67748e5af`, ported as a pure crate:
`dxbc`, `dxil`, `native`, `ir`, `structure`, `spill`, `io`, `resource`, `fold`,
`bvh`, `gfx10/`, `emit/` and `build.rs`. `emit/host.rs`, `emit/validator.rs`,
the D3D12-gated tests and `benches/` are not ported. `NOTICE` lists every
ported file. `cargo test -p riptide-shader`: **178 passed, 2 ignored**; clippy
clean.

## 1. Translate #53

```powershell
cargo run -q -p riptide-shader --bin translate -- `
  %TEMP%\opencode\riptide-psodump-102\40f2f9ed6d702c11.bin `
  %TEMP%\opencode\40f2f9ed.translated.dxbc
```

```text
TRANSLATE ok stage=Cs dxil=2680 user_data_dwords=8 user_data=1 cbvs=[] srvs=[] uavs=[] samplers=1 static_samplers=1 indexed_views=0
```

This is the FSSM/GFX10 program decoded to IR and emitted as a PC DXIL
container; nothing is hand-written.

## 2. Verify with the PSV0 cross-check

```powershell
cargo run -q -p riptide-verify -- --check-psv0 `
  %TEMP%\opencode\40f2f9ed.translated.dxbc
```

```text
checksum: ok (DXC retail 3fc2aaa63db45e354ea05fce9afe893d)
  SFI0 8 B, ISG1 8 B, OSG1 8 B, PSV0 120 B, HASH 20 B, DXIL 2412 B
  triple dxil-ms-dx, version 1.6, valver 1.6, shaderModel cs 6.6
  entryPoints main, xbox.* declarations 0
ok: 2680 B, 6 parts, dxil-ms-dx, cs 6.6
```

`riptide_verify::verify_with_psv0` is the same check the device test runs
before creating the PSO.

## 3. Real host PSO

```powershell
$env:RIPTIDE_NATIVE_CONTAINER = %TEMP%\opencode\riptide-psodump-102\40f2f9ed6d702c11.bin
cargo test -p riptide-render --test native_pso -- --ignored --nocapture
```

```text
adapter: NVIDIA GeForce RTX 5070 (10de:2f04)
NATIVE-PSO ok hash=40f2f9ed6d702c113c6225093e2dcce7a52830bfaacddb0583d4ce1422ba08b5
  stage=Cs dxil=2680 user_data_dwords=8 cbvs=[] srvs=[] uavs=[] static_samplers=1
  pso=0x238625052f0
test result: ok. 1 passed
```

The PSO address is run-dependent; the line's hash, stage, sizes and sampler
count are the stable evidence.

The translated root signature is the ADR 0026 contract: one 32-bit constants
parameter at `b0, space 0` (8 dwords), one static sampler at `s0, space 0`,
flags `CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED | SAMPLER_HEAP_DIRECTLY_INDEXED`
(`0xc00`). The test also pins the PC layouts:

```text
RootConstants 12, RootDescriptor 12, DescriptorTable 16,
RootParameter1 32, StaticSampler 52, RootSignatureDesc1 40,
VersionedRootSignatureDesc 48
```

### Layout finding (first attempt crashed)

The first root-signature attempt raised `STATUS_ACCESS_VIOLATION` inside
`CreateRootSignature`. The D3D12 parameter type order is
`DESCRIPTOR_TABLE=0, 32BIT_CONSTANTS=1, CBV=2, SRV=3, UAV=4` (not the DX11
order); with `0` the constants parameter was read as an empty descriptor table.
The heap flags are `0x400`/`0x800` (not `0x100`/`0x200`). The union also needs
the 16-byte descriptor-table member or `RootParameter1` is 20 bytes instead of
32. The layout test now fails if any of these regress.

## Reconciliation: 209 failed calls vs 219 native containers

The run-102 dump holds **271 unique containers**:

```text
209  the failed compute calls logged in run 102 (unique hashes)
 52  the accepted shape (XBCH + bitcode; includes #52)
 10  native-only containers with no matching log line
219  native-only containers in total (XBCH, no BC C0 DE)
```

The 10 are the dump's tail: they were written in the last 1.1 s
(05:20:04.65..05:20:05.76) while `stderr.log` ends mid-line at 05:20:05.76
(`... cs=0x... from=`), so their `D3D12-PSO compute failed` lines were cut off
when the process/log ended. They have the same 7-part shape
(`SFI0,ISG1,OSG1,PSV0,HASH,DXIL,PRIV`). **209 is the logged failure count; 219 is
the container census**; the difference is instrumentation at the tail, not a
second family.

## Boundary and next

- This slice proves PSO **creation** only. The title's root signature, root
  constants and descriptors are not yet remapped into the translated signature,
  so translated PSOs are not dispatched. That remap is the next slice.
- The live `prepare` gate is unchanged: native-only containers still fail by
  name (`SHADER-PREPARE native console shader: FSSM/XBCH ...`), and #52 keeps
  `Prepared::Unchanged`.
- Pack rule (ADR 0026): the offline build translates every native container and
  fails on a `ShaderError`; live, a missing/failed translation is counted and
  refused by name, never silently skipped.
- The 219 are not batched. `+0xf2cc4b` is not chased. Open: colour twin for
  depth-UAV, placed contents until first use, `#344 pitch_texels`.
