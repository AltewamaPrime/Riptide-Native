# Typed-load lowering: the rewrite is valid, the LLVM 15 re-emission is not (2026-12-02)

`xbox.TypedLoad.i32` is the console typed-buffer load at **opcode 138**. The
translator's standard lowering exists, but every LLVM 15 rewrite is rejected by the
host with `E_FAIL`; the control proves the cause is the **bitcode version**, not the
intrinsic or the resource type.

## Translator's lowering

`victory-shader/src/emit/lower.rs`:

- typed, no format in the instruction (`12896-12905`): `bufferLoad.f32`, **opcode 68**;
- format in the instruction (`7598`, `format_load`): `rawBufferLoad` **139** plus field
  extraction and UNORM/SNORM conversion;
- raw / structured (`12906`+): `rawBufferLoad` 139.

The failing shader's SRV `%2` is `R16G16B16A16_UNORM` (metadata `!10`, format `11`), and
the shader consumes **raw integer fields** (`%97 & 15`, `%97 << 4 & 3840`), not
normalized floats. The two calls are:

```text
%57 = call %dx.types.ResRet.i32 @xbox.TypedLoad.i32(i32 138, %dx.types.Handle %2, i32 %56, i32 65)
%96 = call %dx.types.ResRet.i32 @xbox.TypedLoad.i32(i32 138, %dx.types.Handle %2, i32 %95, i32 65)
```

This is a standard load + format conversion, **not** the 36,096-byte GFX10/wave64 path.

## Rewrites tested

The blob was extracted to temp (38,248 B, blake3 `5e68767498c57eb6`) and rewritten with
LLVM 15:

1. `dx.op.bufferLoad.i32` (68), same operands → `E_FAIL` (`0x80004005`).
2. `dx.op.rawBufferLoad.i32` (139) + 16-bit field extraction → `E_FAIL`.
3. `dx.op.bufferLoad.f32` (68) + `fmul 65535`/`fptoui` conversion → `E_FAIL`.

All three rewrites parse and verify in LLVM 15, and the host **parses** them (no
`Invalid record`), but `CreateComputePipelineState` returns `E_FAIL`.

## Control

Re-emitting the **unmodified** original module through LLVM 15 also returns `E_FAIL`:

```text
SHADER-PROBE lowered=25856 original=38248
D3D12-PSO compute failed hr=0x80004005 ...
```

The original bitcode header is `BC C0 DE 21 0C` (LLVM 7.0.1); the re-emission is
`BC C0 DE 35 14` (LLVM 15). The host cannot use the newer bitcode even when the IR is
unchanged. So the failure is the **re-emission**, not the typed-load lowering.

## Next stop

A bitcode writer matching the console's LLVM 7.0.1 (the translator's
`victory-shader/src/emit/bitcode`) is required to emit the lowered module in a
host-consumable form. This is the translate slice; it is not the GFX10 path and does not
need the 36,096-byte native program. #69 (container parser) and #70 (cache) do not
provide the writer, so this is not a duplicate.

Until then the pre-pass keeps denying the original blob (`SHADER-CONSOLE-ONLY
intrinsic="xbox.TypedLoad.i32" lowering="dx.op.bufferLoad.i32"`), the allow list is
unchanged, and the run stays at 48 host PSOs / 0 draws. The env-gated
`RIPTIDE_SHADER_PROBE` is the test harness for the next attempt; it is off by default.


## Writer analysis (2026-12-02, #77)

`victory-shader/src/emit/bitcode.rs` is a **full re-emitter**, not a patcher:

- its header says "A DXIL module and its LLVM 3.7 bitcode, written with unabbreviated
  records only (the format DXIL fixes; codes from LLVM's `LLVMBitCodes.h`)";
- `write()` (line 552) builds a new `Writer`, emits `BC C0 DE`, then the module block
  from the translator's `V`/`TypeDef`/`Const` IR; it never parses the console bitcode;
- the output is the old, unabbreviated DXIL bitcode format the host accepts (the
  translator's shaders work), not the LLVM 15 re-emission that failed the control.

Size, before starting:

| module | lines | bytes |
| --- | ---: | ---: |
| `emit/bitcode.rs` (writer + IR) | 1,279 | 42,014 |
| `emit/bitcode/opt.rs` (optimizer) | 2,228 | 86,278 |
| `emit/bitcode/census.rs` (counts) | 174 | 6,164 |
| **total** | **3,681** | **134,456** |

The writer is a discrete module with unit tests (`vbr_and_blocks` and others); the
optimizer is not needed for a first integration. A contributor could port `bitcode.rs`
with synthetic round-trip tests; the first integration (the two call sites) is ours.

Consequence: using this writer requires the full module IR (or a new patcher that parses
the original abbreviated bitcode); the translator has no patcher. The writer is the
bigger slice, so it is **not started** here. The pre-pass keeps denying the original blob
until a host-valid lowered blob exists; the allow list is unchanged.


## LLVM 7.0.1 control (2026-12-02, #77)

Obtained the official LLVM 7.0.1 Linux tarball and ran its tools in an Ubuntu 20.04
container (`llvm-dis --version` = 7.0.1). `llvm-dis` disassembled the original DXIL
bitcode to typed-pointer IR; the two `xbox.TypedLoad.i32` calls were replaced with the
translator's `bufferLoad.f32` (68) + `fmul 65535`/`fptoui` conversion, and `llvm-as`
reassembled the module.

The emitted header is:

```text
original:     42 43 c0 de 21 0c 00 00    (DXIL-fixed LLVM 3.7 format)
llvm-as 7.0.1: 42 43 c0 de 35 14 00 00   (LLVM 7 bitcode format)
```

The host parses the 7.0.1 output but `CreateComputePipelineState` returns `E_FAIL`
(`0x80004005`) again (run 98).

So `21 0C` is **not** LLVM 7.0.1's bitcode version; it is the **DXIL-fixed LLVM 3.7**
format, as `victory-shader/src/emit/bitcode.rs` says ("A DXIL module and its LLVM 3.7
bitcode, written with unabbreviated records only"). LLVM 7.0.1's `llvm-as` cannot emit
the host-required format. The writer port is therefore **proven necessary**, and its
target is the LLVM 3.7/DXIL format with unabbreviated records (the translator's writer,
1,279 lines), not an LLVM 7.0.1 tool.

The writer is a discrete module with unit tests; a contributor could port it with
synthetic round-trip tests, and we do the first integration. The pre-pass/allow list
stays unchanged; 48 PSOs, 0 draws, 0 dumps.
