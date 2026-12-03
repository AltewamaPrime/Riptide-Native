# The 7-part PSO family is native FSSM/XBCH, not console DXIL

**Run:** 105 (real device), 2026-12-03.
**Command:**

```powershell
$env:RIPTIDE_FENCE_ORACLE = '1'
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-105-native -RealDevice
```

Log: `%TEMP%\opencode\riptide-probe-105-native\stderr.log`.
Analysis inputs: the run-102 dump at `%TEMP%\opencode\riptide-psodump-102\`
(271 containers, local only; not committed). No crash dump retained; no upload.

## Result

```text
pso=53 failed=0 rebuild=3 prepare=151 native=151 removed=0 refused=0 deviation=1
apu_missing=0 dsp_missing=0
```

- The 53 accepted PSOs are unchanged; #52 (`162216b9cfd91aaf`, call #46 and #52)
  still creates an object.
- Every refused submission is now named:
  `SHADER-PREPARE native console shader: FSSM/XBCH native program`.
- No container reaches the host for those calls, so there is no
  `D3D12-PSO compute failed` and no `E_INVALIDARG` / `E_OUTOFMEMORY` in this run.
- The title still reaches `game_scarlett_master.exe+0xf2cc4b` (line 7010). The
  Bink path-key assert is **not** chased; it follows the PSO family.

## Root cause

The failed family's `DXIL` part has **no LLVM bitcode**. Its `XDAT` table points
at an `XBCH` entry whose zlib stream inflates to an `FSSM` native program. The
first failed call #53 (`40f2f9ed6d702c11`, 1264 B, `DXIL` part 668 B):

```text
DXIL part +0x00  66 00 05 00 a7 00 00 00 "DXIL" 06 01 00 00 90 02 00 00 04 00 00 00
       +0x18  "XDAT" 03 00 00 00 24 00 00 00
       entry 0  kind=0x12 off=0x48 size=16   (hash)
       entry 1  kind=0x0d off=0x58 size=549  ("XBCH")
       entry 2  kind=0x07 off=0x280 size=28  (stripped program-header stub)
       +0x58  "XBCH" 03 00 00 00, packed=525, unpacked=1435, zlib at +0x18
```

Inflating the 525 B stream yields 1435 B starting `46 53 53 4d 01 01 00 00`
(`FSSM`, version `0x101`), not `42 43 C0 DE`. `BC C0 DE` does not occur anywhere
in the part. The console compiler kept the native GFX10 program and stripped the
portable bitcode, so `riptide_dxil` cannot re-emit this container; the earlier
plan to "rebuild it into the PC shape" does not apply.

The accepted #52 (`162216b9cfd91aaf`) is different: its `DXIL` part has the same
`XDAT`/`XBCH` entry **and** `BC C0 DE` at +0x78, and its `STAT` part is a second
program (`BC C0 DE` at +0x18). The host compiles the bitcode; the native entry is
extra.

## Discriminator (observed, not assumed)

Across all 271 dumped containers:

```text
XBCH + no BC C0 DE      219   <- native-only; host cannot compile
XBCH + BC C0 DE          52   <- bitcode present (includes #52)
no XBCH + no BC           0
no XBCH + BC              0
```

So the refusal requires **both** the kind `0x0d` `XBCH` entry and the absence of
`BC C0 DE`. Checking only `XBCH` would wrongly refuse the 52 accepted shapes.

Verified on the dumped bytes with a temporary loader test (run, then deleted):
`prepare("162216b9cfd91aaf") == Ok(Unchanged)` and
`prepare("40f2f9ed6d702c11") == Err(Native(...))`.

## Implemented

`crates/riptide-loader/src/hle/shader.rs`:

- `PrepareError::Native(&'static str)` and its `Display`.
- `native_blob(container)`: parses the `DXIL` part, returns `None` when any
  `BC C0 DE` is present, then walks `XDAT` for kind `0x0d` + `XBCH`.
- `prepare` checks `native_blob` **before** the bytecode pre-pass, so the console
  blob is named instead of being handed to the host unchanged.
- Two unit tests: native is named; `XBCH` + `BC C0 DE` stays on the bytecode
  path. The test container is assembled with the new
  `riptide_dxbc::build(parts)` (reference container layout + retail digest,
  unit-tested).

`crates/riptide-verify` and the accepted-container path are unchanged.

## Why this is not yet a fix

Translating `FSSM`/GFX10 to PC DXIL is a real front end, not a container patch.
The reference tree already has it and ADR 0001 item 5 sanctions porting it:

- `public-v082/crates/victory-shader/src/native.rs` — `XBCH`/`FSSM` parse, zlib
  payload, per-stage records (`native.rs:1-69`, `:575-679`).
- `public-v082/crates/victory-shader/src/gfx10/` — GFX10 instruction decode.
- `public-v082/crates/victory-shader/src/emit/` — PC DXIL SM 6.6 emission;
  `translate(container) -> HostShader` at `emit/mod.rs:587`.
- The emitted shader uses its own binding scheme (`b0, space 0` user data,
  descriptor-heap indexing, static samplers; `HostShader` at
  `emit/mod.rs:463-499`). The host root signature and constant/descriptor binds
  must be translated with it (`victory-gpu/src/pipeline/root.rs`,
  `pipeline/host.rs`), or the PSO will not match the title's root signature.

This is the next slice; it is deliberately not started by substituting the
emitted `dxil` alone.

**Update (same day):** the front end is ported and #53 is translated, verified
with the PSV0 cross-check, and accepted by a real compute PSO. See
[`2026-12-03-native-shader-vertical-slice.md`](2026-12-03-native-shader-vertical-slice.md)
and ADR 0026. The live gate is unchanged until the bind remap lands.

## Open records

- Colour twin for a UAV write to a depth target.
- Placed-resource contents unfilled until first use.
- `#344 pitch_texels` queued.
- `+0xf2cc4b` stays unchased until the native shader family compiles.
