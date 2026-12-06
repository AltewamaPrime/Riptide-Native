# s_bitreplicate_b64_b32

Status: **VERIFIED** against AMD's RDNA 1.0 ISA reference on 2026-12-06.

## Definition

`S_BITREPLICATE_B64_B32` replaces every bit of its 32-bit scalar source with two
copies of itself in the 64-bit scalar destination:

```text
for i in 0 ... 31 do
    D.u64[i * 2 + 0] = S0.u32[i]
    D.u64[i * 2 + 1] = S0.u32[i]
endfor
```

Source bit 31 lands in destination bits 63:62, source bit 0 in bits 1:0. Two
applications turn a quad mask into a pixel mask; the inverse operation is
`S_QUADMASK_B64`. The instruction does not change SCC.

## Citation

Advanced Micro Devices, Inc., *"RDNA 1.0" Instruction Set Architecture Reference
Guide*, 25 September 2020, section 12.3 "SOP1 Instructions", opcode 59, page 114
of 259; also section 5.7 "Bit-Wise Instructions", page 37 of 259.
<https://gpuopen.com/download/RDNA_Shader_ISA_25September2020.pdf>, checked
2026-12-06.

Section 12.3 reads "Replicate the low 32 bits of S0 by 'doubling' each bit",
followed by the loop above. Section 5.7 summarizes it as
`D = { ... S0[1], S0[1], S0[0], S0[0] }` and notes that two of these
instructions are the inverse of `S_QUADMASK`.

## Encoding

SOP1, opcode `0x03b` (59). `crates/riptide-shader/src/gfx10/opcodes.rs:165`.

## Operand widths

The decoder's `salu_dwords` (`crates/riptide-shader/src/gfx10/fields.rs:790`)
lists `s_bitreplicate_b64_b32` with `(2, 1, 1)`: the destination `SDST` is a
two-dword scalar pair `s[d:d+1]` and `SSRC0` is one dword. The IR writes both
destination dwords through `add_regs` (`crates/riptide-shader/src/ir.rs:1967`)
and `writes_scc` (`crates/riptide-shader/src/ir.rs:1906`) leaves it out,
matching the ISA's "SCC? n".

The mnemonic ends in `_b32` because the source is 32-bit; the destination pair
is 64-bit.

## Implementation

`Lower::sop` in `crates/riptide-shader/src/emit/lower.rs` handles the pair
before its `_b64`-suffix branch. It splits the source into its low and high 16
bits and spreads each half's bits with the mask sequence `0x00ff00ff`,
`0x0f0f0f0f`, `0x33333333`, `0x55555555`, then ORs the result with itself
shifted left by one. The fixture-only constant tracer in
`crates/riptide-shader/src/emit/instruction_fixtures.rs` evaluates the same
loop for `value` and `value_hi`.

## Fixture

`crates/riptide-shader/tests/fixtures/instructions/s_bitreplicate_b64_b32.txt`
uses `S0 = 0x12345678`, whose bits fill both halves, so the destination is
`0x030c0f30_333c3fc0`. The source is not a bit-reversal palindrome. A 32-bit
result (`0x12345678_00000000`), a copy of the source into both halves
(`0x12345678_12345678`), a bit reverse of the source or result
(`0x03fc3ccc_0cf030c0`), and every nonzero rotate give a different pair.

## Evidence

`docs/evidence/2026-12-06/2026-12-06-bitreplicate64.md`.
