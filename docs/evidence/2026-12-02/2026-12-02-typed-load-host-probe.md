# Typed-load lowered blob: host probe result (2026-12-02, #77)

The lowered blob reaches the host and `CreateComputePipelineState` rejects it
with **`E_FAIL` (`0x80004005`)**. The count stays at 48 PSOs.

## Run

```text
RIPTIDE_SHADER_PROBE=C:\Users\Nix\AppData\Local\Temp\opencode\shader-49-lowered.bin
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 \
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe \
  -Cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-probe-49 -RealDevice
```

Runner `sha256=6FE9C55DDD75C93CE111FF994E8DEF2DB2497521A262D95C83436FF930220854`,
cache `riptide-probe-49`, 120 s bound, lock released by the launcher.

## Sequence

```text
D3D12-PSO compute call #47 ... blake3=4ddd6f9702fab2a7 bytes=4500
D3D12-PSO compute object=0x1a178d65860 ...
D3D12-PSO compute call #48 root=0x1a0a7541140 cs=0x7ff8f388c1b0
  from=riptide-image-2d3fbea0ca5034e7.dll+0x2c1b0 bytes=38248
  magic=[44, 58, 42, 43] blake3=5e68767498c57eb6 node_mask=0 flags=0x0
SHADER-PROBE lowered=28108 original=38248 path="...\shader-49-lowered.bin"
CPP-THROW type=Some(".?AV_com_error@@") pretty=Some("_com_error")
  image=Some("D3D12Core.dll+0x2fb060")
CPP-THROW words=[0x7ff90ffa8938, 0x80004005, 0x0, 0x0, ...]
CPP-THROW com_error hr=0x80004005
D3D12-PSO compute failed hr=0x80004005 root=0x1a0a7541140
  cs=0x7ff8f388c1b0 from=...dll+0x2c1b0 bytes=38248
  blake3=5e68767498c57eb6 -> E_FAIL
```

There is no `SHADER-CONSOLE-ONLY` line: the pre-pass accepted the lowered bytes
(the console name is gone; it still denies the original). The host threw a clean
COM `E_FAIL` from `D3D12Core.dll` (`CreateComputePipelineState`), not the earlier
LLVM abort on the console bitcode, so it parsed the module and rejected it during
validation/compilation. No validator message is surfaced; the title then raised a
fatal and the launcher removed its 21,767,446-byte dump and the crash log.

Result: **48 host PSOs, 0 draws, 0 dumps.** The pre-pass deny and allow list are
unchanged.

## What the lowered module does

- both `xbox.TypedLoad.i32` calls (opcode 138, format operand 65) become
  `dx.op.bufferLoad.f32` (68, offset 0) + per-channel `extractvalue`,
  `fmul 65535.0`, `fptoui`, rebuilt into `%dx.types.ResRet.i32` with
  `insertvalue` (status at `[4]`);
- the console declaration is dropped; 28,108 bytes, `BC C0 DE 21 0C`.

## Open questions for the next decision

1. **Resource class.** `!dx.resources` names the SRV class
   `class.StructuredBuffer<D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC>` (type 58,
   pointer 59) and records `format 12` at element 7. If the handle is a
   structured buffer, `bufferLoad.f32` (a typed-buffer load) is the wrong op;
   the structured path is `rawBufferLoad` at an element/byte address.
2. **Fourth operand.** `65` is not a byte offset. If it is the GFX10 format
   `16_16_16_16_UNORM`, the format cannot apply to a structured buffer; if it is
   something else, the byte address and channel count need re-deriving.
3. **Writer vs lowering.** The writer is byte-exact against the translator's
   baseline, but this is the first time its output is fed to this host. A control
   that re-emits an already-accepted shader (same reader -> writer path, no typed
   load) would separate a writer problem from a lowering problem.
