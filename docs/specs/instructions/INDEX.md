# Instruction spec index

One row per GFX10 instruction that has a fixture or a per-instruction spec.
The fixture is the executable part; the other columns say how far the
instruction has been taken.

| Column | Meaning |
| --- | --- |
| `spec` | A per-instruction note exists in this directory: encoding, operands, result and SCC. |
| `fixture` | `crates/riptide-shader/tests/fixtures/instructions/<mnemonic>.txt` exists and runs in `cargo test --locked -p riptide-shader instruction_fixtures`. |
| `lowering` | `crates/riptide-shader/src/emit/lower.rs` has a handler for the instruction. |
| `native-verified` | The translated result was checked against the console's result in a title run, with evidence under `docs/evidence/`. |

| Mnemonic | Spec | Fixture | Lowering | Native verified |
| --- | --- | --- | --- | --- |
| `s_mov_b32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_mov_b32.txt) | yes, [`lower.rs:7265`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bfe_u32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bfe_u32.txt) | yes, [`lower.rs:7358`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bfe_u64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bfe_u64.txt) | yes, [`lower.rs:7106`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bfe_i64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bfe_i64.txt) | yes, [`lower.rs:7106`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_pack_ll_b32_b16` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_pack_ll_b32_b16.txt) | yes, [`lower.rs:7366`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_pack_lh_b32_b16` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_pack_lh_b32_b16.txt) | yes, [`lower.rs:7366`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_pack_hh_b32_b16` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_pack_hh_b32_b16.txt) | yes, [`lower.rs:7366`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bfm_b64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bfm_b64.txt) | yes, [`lower.rs:7168`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bcnt0_i32_b32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bcnt0_i32_b32.txt) | yes, [`lower.rs:7338`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bcnt0_i32_b64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bcnt0_i32_b64.txt) | yes, [`lower.rs:6986`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_ff0_i32_b32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_ff0_i32_b32.txt) | yes, [`lower.rs:7338`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_ff0_i32_b64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_ff0_i32_b64.txt) | yes, [`lower.rs:7009`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_flbit_i32_b64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_flbit_i32_b64.txt) | yes, [`lower.rs:7061`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bitset0_b64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bitset0_b64.txt) | yes, [`lower.rs:7194`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bitset1_b64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bitset1_b64.txt) | yes, [`lower.rs:7194`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_brev_b64` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_brev_b64.txt) | yes, [`lower.rs:7034`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_bitreplicate_b64_b32` | [yes](s_bitreplicate_b64_b32.md) | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_bitreplicate_b64_b32.txt) | yes, [`lower.rs:6949`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_absdiff_i32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_absdiff_i32.txt) | yes, [`lower.rs:7441`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_cmov_b32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_cmov_b32.txt) | yes, [`lower.rs:7303`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_cmovk_i32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_cmovk_i32.txt) | yes, [`lower.rs:7311`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_movrels_b32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_movrels_b32.txt) | yes, [`lower.rs:7316`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `s_sext_i32_i16` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/s_sext_i32_i16.txt) | yes, [`lower.rs:7401`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `v_mad_u32_u16` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/v_mad_u32_u16.txt) | yes, [`lower.rs:11545`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `v_mad_i32_i16` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/v_mad_i32_i16.txt) | yes, [`lower.rs:11545`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `v_add_nc_i32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/v_add_nc_i32.txt) | yes, [`lower.rs:11422`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `v_mul_lo_i32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/v_mul_lo_i32.txt) | yes, [`lower.rs:11477`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `v_mad_i64_i32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/v_mad_i64_i32.txt) | yes, [`lower.rs:9544`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `v_cvt_pknorm_u16_f32` | [yes](v_cvt_pknorm_u16_f32.md) | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/v_cvt_pknorm_u16_f32.txt) | yes, [`lower.rs:11807`](../../../crates/riptide-shader/src/emit/lower.rs) | no |
| `v_cvt_pk_u16_u32` | no | [yes](../../../crates/riptide-shader/tests/fixtures/instructions/v_cvt_pk_u16_u32.txt) | yes, [`lower.rs:10201`](../../../crates/riptide-shader/src/emit/lower.rs) | no |

The `s_mov_b32` and `s_bfe_u32` rows are the seed cases for the harness itself.
`native-verified` stays `no` until a title run records the console and host
results side by side; the existing handlers being used by translated programs
is not that measurement.

## Fixture format

A fixture is named for the mnemonic and holds one or more cases:

```text
case
words: be850385 bf810000
text:  s_mov_b32 s5, 5
value: 0x00000005
scc:   untouched
```

- `words` are hand-assembled GFX10 dwords in hex, at most two per line. The
  harness decodes them, asserts the last instruction before `s_endpgm` is the
  file's mnemonic, and asserts its SP3 text.
- `text` is the decoder's SP3 form of that instruction.
- `value` is the constant its destination traces to at the IR, or `-` when the
  operands are registers.
- `value_hi` is the same for the high dword of a 64-bit destination pair (VGPR
  or SGPR); it needs a constant `value`.
- `scc` is `zero`, `nonzero` or `untouched`.

Fixtures stay under 4 KiB, contain only `.txt`/`.md`, and must not contain
`DXBC`, `DXIL`, `ACCC` or `XEX2` magic. `tools/payload-guard.py` enforces all
four rules.

## Adding a mnemonic

1. Add `tests/fixtures/instructions/<mnemonic>.txt` with at least one case.
2. Extend the constant tracer in
   `crates/riptide-shader/src/emit/instruction_fixtures.rs` if the case has a
   constant `value`; use `-` for a register-only case.
3. Add a row here with the four statuses.
