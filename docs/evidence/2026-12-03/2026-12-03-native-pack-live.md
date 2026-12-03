# Native pack: offline translation, live #53 PSO, and loader setters

**Run:** 106 (release loader), 2026-12-03.
**Pack:** `%TEMP%\opencode\riptide-native-53-release.hsh`
(built offline; local only, not committed).
**Input:** `%TEMP%\opencode\riptide-psodump-102\40f2f9ed6d702c11.bin`.
No game data in the repository; no crash dump retained or uploaded.

## Offline translation → pack entry

```powershell
cargo run --release -q -p riptide-render --bin native_pack -- `
  %TEMP%\opencode\riptide-psodump-102\40f2f9ed6d702c11.bin `
  %TEMP%\opencode\riptide-native-53-release.hsh 1 0
```

```text
NATIVE-PACK ok stage=Cs entries=1 key=0ecc2a79ff7345bd6d2198104554870fb2971d4e4e1dbca573672b5387474f10
  dxil=2680 pack=2915
```

The key is `PipelineKey::derive(stage, console_container, flags)` where
`flags = "riptide-native-v1" ++ node_mask ++ pso_flags ++ translation_fingerprint()`.
The fingerprint includes `cfg!(debug_assertions)`, so the offline tool and the
release loader must be built in the same profile; a debug pack key
(`751c2e…`) does not match and was not used. The entry blob is the
`HostShader` encoding (`dxil` + user data + samplers + root slots + indexed
views), written by `riptide-shader`'s new `encode_host_shader` and decoded by
the loader. `cargo test -p riptide-shader emit::pack`: 2 passed (round trip,
bad magic/version/truncation).

The front end translates only offline. The loader's native path computes the
same key, looks it up, decodes, and runs `verify_with_psv0` on the entry; it
never calls `translate`.

## Live run

```powershell
$env:RIPTIDE_NATIVE_PACK = %TEMP%\opencode\riptide-native-53-release.hsh
$env:RIPTIDE_FENCE_ORACLE = '1'
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-106-nativepack -RealDevice
```

```text
NATIVE-PACK loaded 2915 bytes from ...\riptide-native-53-release.hsh
D3D12-PSO compute call #53 ... bytes=1264 blake3=40f2f9ed6d702c11 node_mask=1
SHADER-TRANSLATED original=1264 dxil=2680 stage=Cs user_data_dwords=8
  root=0x20cf9abb490 node_mask=1 flags=0x0 blake3=40f2f9ed6d702c11
NATIVE-ROOT created root=0x20cf9ab0c60 params=1 samplers=1 flags=0x0xc00
NATIVE-PSO registered pso=0x20cf9941d50 root=0x20cf9ab0c60 cs=0xeea11cd9a0
D3D12-PSO compute object=0x20cf9941d50 root=0x20cf9abb490 ... bytes=1264 node_mask=1
```

Counters:

```text
pso=54  failed=0  translated=1  registered=1  removed=0  deviation=0
native_refused=41 (unique hashes; the run stops before the rest is submitted)
```

#52 `162216b9cfd91aaf` is still accepted at call #46 (`Prepared::Unchanged`).
The first translated container reaches the host and creates a PSO with the
translated root signature; the device is not removed.

## Loader setters

`ListObject` now carries a `ListNative` binding. The list vtable implements:

- `SetPipelineState`: forwards to the host and selects the translated
  pipeline from the registry (keyed by the host PSO). A translated PSO binds
  its own root signature.
- `SetDescriptorHeaps`: forwards and records the first heap's GPU handle start.
- `SetComputeRootSignature`: binds the translated root for a translated
  pipeline, the title's root otherwise.
- `SetComputeRootDescriptorTable`: records the title table offset
  (`handle - heap_start`) and sets `b0` through `map_user_data`.
- `SetComputeRoot32BitConstant(s)`: records the title constants and sets `b0`
  through `map_user_data`.
- A missing heap, a table before the heap, a kind mismatch, or an
  unexpressible declaration logs `NATIVE-BIND ... <error> -> E_NOTIMPL`; it
  never substitutes zeros.

Unit tests:

- `crates/riptide-render/src/roots.rs`: 5 passed, including the table →
  `b0[4]` and constants → `b0[0]` mapping and the CBV-is-a-descriptor contract
  (the sample's `unorm` bit is 0; the title CBV holds inverse dimensions).
- `crates/riptide-loader/src/hle/native_bind.rs`: 2 passed; the title table at
  `0x1060` (heap start `0x1000`) becomes `b0[4] = 0x60`, constants `[7,8,9]`
  become `b0[0] = 9`, and a descriptor declaration fails by name.

The live run did not reach a dispatch (it stops at the next wall below), so no
`NATIVE-BIND` line was emitted; the setters are wired and tested but not yet
exercised by the title.

## New first failure (not chased)

After #53's PSO the title creates two more placed SRVs and then:

```text
MISSING-D3D12 Allocator.AllocationCallback from game_scarlett_master.exe+0x188501 -> E_NOTIMPL
EXCEPTION first code=0xc0000005 rip=0x7ff8eff3742f ... info1=0xd
```

The allocator callback is the next named wall; the AV follows it. `+0xf2cc4b`
is not reached and stays unchased. `deviation=0` because the run stops before
the pool-end path.

## Rules kept

- #52 stays on the bitcode path; native containers without a pack entry are
  refused by name and counted (`native_refused=41`), never silently skipped.
- Offline, a translation failure is a non-zero build error (the pack tool
  exits 1 and writes nothing).
- The 219 are not batched; #53 is the only translated container. Colour twin,
  placed contents and `#344` remain open.
