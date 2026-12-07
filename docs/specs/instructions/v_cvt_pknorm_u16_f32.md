# v_cvt_pknorm_u16_f32

Status: **VERIFIED** against AMD's RDNA 1.0 ISA reference and Direct3D 11.3's
FLOAT to UNORM conversion on 2026-12-07. The rule is verified; the instruction
has **not** been measured on console silicon, so the index's `native-verified`
column stays `no`.

## Definition

`V_CVT_PKNORM_U16_F32` converts two f32 sources to two unsigned normalized
16-bit integers and packs them into one dword:

```text
D.u16_lo = unorm16(S0.f32)
D.u16_hi = unorm16(S1.f32)

unorm16(c):
    if c is NaN:          return 0
    c = clamp(c, 0, 1)
    return floor(c * 65535.0 + 0.5)
```

The rounding is ties-up (toward positive infinity after the clamp): the
conversion adds 0.5 and drops the fraction. It is not round-to-nearest-even.
SCC is untouched, and the result is an integer, so the VOP3 CLAMP and OMOD
output modifiers do not apply.

## Citation

AMD, *"RDNA 1.0" Instruction Set Architecture Reference Guide*, 25 September
2020, section 12.12 "VOP3A & VOP3B Instructions", opcode 873 (0x369), page 169
of 259 (PDF page 178): <https://gpuopen.com/download/RDNA_Shader_ISA_25September2020.pdf>,
checked 2026-12-07. It reads:

```text
873 V_CVT_PKNORM_U16_F32
Convert two single-precision floats into a packed unsigned normalized value.
    D.u16_lo = (unorm)S0.f32;
    D.u16_hi = (unorm)S1.f32.
```

The same guide's opcode table (section 13.3, page 236 of 259) lists 873
`V_CVT_PKNORM_U16_F32`.

The RDNA guide names the conversion `(unorm)` but does not spell out its
rounding. AMD's GCN3 ISA names it as the DirectX conversion, which is the
missing definition. Advanced Micro Devices, Inc., *"AMD GCN3" Instruction Set
Architecture Reference Guide*, revision 1.1, 2016, chapter 12 "VOP3 3 in, 1
out Instructions (VOP3a)", printed page 12-133 (PDF page 239):
<https://gpuopen.com/download/AMD_GCN3_Instruction_Set_Architecture_rev1.1.pdf>,
checked 2026-12-07. It reads:

```text
Instruction V_CVT_PKNORM_U16_F32
Description DX Float32 to UNORM16, an unsigned, normalized 16-bit value.
D = {(unorm)S1.f, (unorm)S0.f}.
Microcode VOP3a Opcode 661 (0x295)
```

GCN3 encodes the instruction at a different opcode; only its description of
the conversion is used here. That definition is Direct3D 11.3's, quoted from
Microsoft, *Direct3D 11.3 Functional Specification*, section 3.2.3.6
"FLOAT -> UNORM":
<https://microsoft.github.io/DirectX-Specs/d3d/archive/D3D11_3_FunctionalSpec.htm>,
checked 2026-12-07. It reads:

```text
Suppose the starting value is c
If c is NaN, the result is 0
If c > 1.0f, including INF, it is clamped to 1.0f. If c < 0.0f, including
-INF, it is clamped to 0.0f.
Convert from float scale to integer scale: c = c * (2^n -1).
Convert to integer:
c = c + 0.5f.
Drop the decimal fraction, and the remaining floating point (integral) value is
converted directly to an integer.
```

Section 3.2.2 names FLOAT -> UNORM as one of the conversions that uses
round-to-nearest rather than the round-to-nearest-even default, and section
22.19.1 defines the `_sat` modifier as `min(1.0f, max(0.0f, value))` with
`sat(NaN) returns 0`. Section 22.13.4 defines `ftou` as the saturating,
round-toward-zero float-to-unsigned conversion used for the integer step.

The verdict is **VERIFIED** for the conversion rule: the instruction is the
DX FLOAT -> UNORM16 conversion, and D3D11.3 defines the ideal conversion.
Section 3.2.3.6 also permits 0.6 ULP tolerance on the integer side; this
arm follows the ideal `+ 0.5` rule, and no console silicon measurement was
made. CLRX's *GcnInstrsVop3* page offers a different pseudo-code with
`RNDNEINT` while marking its own rounding note `(??)`; it is a secondary
source with no primary citation for that detail, so this spec follows
AMD's "DX" designation and the D3D rule instead.

## Encoding

VOP3A, opcode 0x369 (873). `crates/riptide-shader/src/gfx10/opcodes.rs:763`.
The opcode takes two sources, not three
(`crates/riptide-shader/src/gfx10/fields.rs:718`), and a 32-bit VGPR
destination.

## Operand widths and modifiers

Both sources are 32-bit floats and the destination is one dword. The source
abs/neg modifiers are read with the shared float-source path (`fsrc`); no
fixture case sets those bits, so their handling is not fixture-covered.
CLAMP and OMOD
are output modifiers for floating-point results and are ignored for integer
or bit results (RDNA 1.0 guide, section 6.2, page 45 of 259); the shared
integer write refuses them instead of applying them, exactly as the sibling
`v_cvt_pk_u8_f32` arm does.

## Implementation

`Lower::integer` in `crates/riptide-shader/src/emit/lower.rs:11788` reads both
sources with `fsrc`, then for each half:

1. DXIL `saturate` (`dx.op.unary.f32` opcode 7) clamps to [0,1] and maps NaN
   to 0, matching D3D11.3 sections 3.2.3.6 and 22.19.1;
2. multiplies by the f32 constant 65535.0;
3. adds the f32 constant 0.5;
4. casts with `fptoui` (D3D11.3 section 22.13.4), which drops the fraction.

The low half is ORed with the high half shifted left by 16. The fixture-only
constant tracer in `crates/riptide-shader/src/emit/instruction_fixtures.rs:585`
evaluates the same rule, and the test-only module evaluator
(`crates/riptide-shader/src/emit/bitcode.rs:429`) folds the emitted float
chain so the fixture can assert the lowered constant as well as the IR one.

## Fixture

`crates/riptide-shader/tests/fixtures/instructions/v_cvt_pknorm_u16_f32.txt`
uses `s_mov_b32 s5` and `s_mov_b32 s6` for the two sources, then
`v_cvt_pknorm_u16_f32 v0, s5, s6`, then `s_endpgm`
(`d7690000 00000c05` is the instruction's word pair).

| Case | S0 | S1 | `value` | Separates |
| --- | --- | --- | --- | --- |
| 1 | 0.0 | 0.5 | `0x80000000` | rounding (0x8000) from truncation (0x7fff) |
| 2 | 1.0 | 0.25 | `0x4000ffff` | the top of the range and a non-tie fraction |
| 3 | 2.5 | -0.5 | `0x0000ffff` | the upper clamp and negative-input handling |
| 4 | qNaN | 1.0 | `0xffff0000` | NaN gives 0, not 0xffff |
| 5 | `0x37000080` | 0.0 | `0x00000001` | ties-up from ties-even |

Case 3's unclamped scale would be `2.5 * 65535 + 0.5 = 163838` for the low
half, so the upper clamp is pinned. The negative high half reaches 0 through
`ftou` even without the explicit `saturate`, because D3D's `ftou` saturates
negatives to 0; that half therefore pins negative-input handling, not the
lower clamp on its own. Case 1's `0.5 * 65535 = 32767.5` rounds to 0x8000
and truncates to 0x7fff. Case 5's `0x37000080 * 65535` rounds to exactly 0.5
in f32: adding 0.5 gives 1, while round-to-nearest-even would give 0.

## Evidence

`docs/evidence/2026-12-07/2026-12-07-v-cvt-pknorm-u16-f32.md`.
