command: cargo test --locked -p riptide-shader instruction_fixtures
date: 2026-12-06
host: Windows 11 x64 (DESKTOP-6E325B7), AMD Ryzen 7 7800X3D, NVIDIA RTX 5080, Rust 1.98.1, cargo 1.98.1; no GPU or title used
result: the s_absdiff_i32, v_mad_u32_u16 and v_mad_i32_i16 fixtures pass with the lowered value asserted, and one mutation per fixture fails
title: s_absdiff_i32 and the v_mad u16 pair (#1057, claim #1067)

# s_absdiff_i32 and the v_mad u16 pair (#1057, claim #1067)

This entry records the offline proof for one SOP2 and two VOP3 instructions.
The decoder and the encoding tables already name them; only the lowering, the
fixture tracer and the status ledger were missing.

## SCC source for s_absdiff_i32

The catalogue flagged this SCC definition as unconfirmed, so it was checked
before the arm was written. Two independent ISA transcriptions agree:

- CLRX's GCN ISA SOP2 reference, `doc/GcnInstrsSop2.md`, section
  `S_ABSDIFF_I32`: `SDST = ABS(SSRC0 - SSRC1)` and `SCC = SDST != 0`.
- gem5's RDNA/Vega SOP2 implementation,
  `src/arch/amdgpu/vega/insts/sop2.cc`, `Inst_SOP2__S_ABSDIFF_I32::execute`,
  repeats the ISA comment `SCC = 1 if result is non-zero` and computes
  `sdst = std::abs(src0.rawData() - src1.rawData()); scc = sdst.rawData() ? 1 : 0;`.
- LLVM's `lib/Target/AMDGPU/SIInstructions.td` puts `S_ABSDIFF_I32` in
  `let Defs = [SCC]`.

The AMD PDF itself could not be fetched from this session (both known URLs
timed out), so the definition is **VERIFIED against the two ISA transcriptions
and LLVM's SCC declaration above**, not against the PDF text. The result is the
shared "D is not zero" tail, not a carry or signed-overflow rule.

## Arms and formulas

`s_absdiff_i32` is at `crates/riptide-shader/src/emit/lower.rs:7427`, next to
`s_abs_i32`. It computes the wrapped 32-bit difference, turns the sign bit into
a mask (all ones when negative) and applies the mask:

- `d = S0 - S1` modulo 2^32.
- `mask = 0 - (d >>u 31)`, so 0 or 0xffffffff.
- `D = (d ^ mask) - mask`, which is `|d|` and leaves `INT_MIN` as `0x80000000`.
- SCC is the shared tail's `D != 0` (`lower.rs:7489`). The IR already lists the
  `absdiff` stem in `writes_scc` (`crates/riptide-shader/src/ir.rs:1937`), so
  no IR change was needed.

`v_mad_u32_u16` and `v_mad_i32_i16` share the arm at
`crates/riptide-shader/src/emit/lower.rs:11508`:

- `v_mad_u32_u16`: `D = (S0 & 0xffff) * (S1 & 0xffff) + S2` modulo 2^32.
- `v_mad_i32_i16`: `D = sext16(S0) * sext16(S1) + S2` modulo 2^32.

The arm shifts each of the first two sources left 16 and shifts it back, with a
logical shift for the unsigned form and an arithmetic shift for the signed form,
then multiplies into the full 32 bits and adds the third operand. The CLRX VOP3
reference (`doc/GcnInstrsVop3.md`) gives the same formulas for these names on
GCN 1.4 (its opcodes 0x1f1 and 0x1f2; GFX10 renumbers the same instructions to
0x373 and 0x375, the encodings in `crates/riptide-shader/src/gfx10/opcodes.rs:770-771`).
Neither VOP3 form writes SCC, so both fixtures assert `scc: untouched`.

## Fixtures

Each file holds one hand-assembled case. The words encode the instruction and
the trailing `s_endpgm`.

| Fixture | Words | Text | Value | SCC |
| --- | --- | --- | --- | --- |
| `s_absdiff_i32` | `960283c5 bf810000` | `s_absdiff_i32 s2, -5, 3` | `0x00000008` | nonzero |
| `v_mad_u32_u16` | `d7730000 020504ff`, `0000ffff bf810000` | `v_mad_u32_u16 v0, lit(0x0000ffff), 2, 1` | `0x0001ffff` | untouched |
| `v_mad_i32_i16` | `d7750000 020506c2`, `bf810000` | `v_mad_i32_i16 v0, -2, 3, 1` | `0xfffffffb` | untouched |

Each case discriminates the detail it pins:

- `s_absdiff_i32`: plain subtraction gives `0xfffffff8`, not `8`.
- `v_mad_u32_u16`: keeping only the low 16 bits of the product gives `0xffff`
  after the add, not `0x1ffff`. The issue's parenthetical `0xfffd` does not
  follow its own arithmetic; the measurement (65535) is recorded here.
- `v_mad_i32_i16`: zero-extending the low halves gives
  `0xfffe * 3 + 1 = 0x2fffb`, not `0xfffffffb`.

## Harness extension

`crates/riptide-shader/src/emit/instruction_fixtures.rs` gained the constant
arithmetic for the three mnemonics (`trace` at lines 454, 535 and 541), the
`s_absdiff_i32` SCC evaluator at line 681, and one assertion change. Before this
change `run_case` only compared a lowered constant when the destination was an
SGPR, so a wrong VOP3 arm could pass while the IR tracer asserted the expected
value. The assertion at `instruction_fixtures.rs:362-395` now looks up
`destination_value` for either an SGPR or a VGPR; the `value_hi` path still
requires a scalar pair. This is the documented extension point in
`docs/specs/instructions/INDEX.md`, "Adding a mnemonic", step 2.

`crates/riptide-shader/src/resource.rs` did not need the parity fold: the
fixtures consume the lowered constants through `scalar_values`, and resource
tracking still sees an unknown value for an unused write. No decoder change was
made.

## Passing run

```text
> cargo test --locked -p riptide-shader instruction_fixtures
running 1 test
test emit::instruction_fixtures::instruction_fixtures_match_their_expected_values ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 194 filtered out; finished in 0.01s
```

## Mutation proof: s_absdiff_i32 without the absolute value

The final expression was temporarily changed to return the plain difference
(`(d, None)`) while the fixture stayed at `value: 0x00000008`.

```text
> cargo test --locked -p riptide-shader --lib instruction_fixtures
assertion `left == right` failed: .../s_absdiff_i32.txt:3: lowering evaluated a different constant
  left: 4294967288
 right: 8
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 194 filtered out
```

The left value is `0xfffffff8`. The arm was restored and the fixture passed
again.

## Mutation proof: v_mad_u32_u16 with a 16-bit product

The result of the multiply was temporarily masked to `0xffff` for
`v_mad_u32_u16` only, the naive width error the fixture pins.

```text
> cargo test --locked -p riptide-shader --lib instruction_fixtures
assertion `left == right` failed: .../v_mad_u32_u16.txt:3: lowering evaluated a different constant
  left: 65535
 right: 131071
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 194 filtered out
```

The left value is `0xffff`; the right value is `0x1ffff`. The arm was restored
and the fixture passed again.

## Mutation proof: v_mad_i32_i16 with zero extension

The arithmetic shift was temporarily replaced with a logical shift for
`v_mad_i32_i16` only, so the negative low half read as `0xfffe`.

```text
> cargo test --locked -p riptide-shader --lib instruction_fixtures
assertion `left == right` failed: .../v_mad_i32_i16.txt:3: lowering evaluated a different constant
  left: 196603
 right: 4294967291
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 194 filtered out
```

The left value is `0x2fffb`; the right value is `0xfffffffb`. The arm was
restored and the fixture passed again.

## Gates

```text
> cargo fmt --all -- --check
(no output; exit 0)

> cargo clippy --locked -p riptide-shader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.13s
exit 0

> cargo test --locked -p riptide-shader
test result: ok. 193 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 2.13s
exit 0

> cargo test --locked --workspace
exit 0; every `test result:` line is `ok` and no line is `FAILED`

> cargo clippy --locked --workspace --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 7.05s
exit 0

> python tools/payload-guard.py crates/riptide-shader/tests/fixtures/instructions/s_absdiff_i32.txt crates/riptide-shader/tests/fixtures/instructions/v_mad_u32_u16.txt crates/riptide-shader/tests/fixtures/instructions/v_mad_i32_i16.txt
payload-guard: checked 3 path(s); 0 problem(s)

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 172 entries, 0 stale
```

## Scope

Changed:

- `crates/riptide-shader/src/emit/lower.rs`
- `crates/riptide-shader/src/emit/instruction_fixtures.rs` (harness extension)
- `crates/riptide-shader/tests/fixtures/instructions/s_absdiff_i32.txt`
- `crates/riptide-shader/tests/fixtures/instructions/v_mad_u32_u16.txt`
- `crates/riptide-shader/tests/fixtures/instructions/v_mad_i32_i16.txt`
- `docs/specs/instructions/INDEX.md`
- `docs/evidence/2026-12-06/2026-12-06-absdiff-vmad.md`
- `docs/evidence/INDEX.md`

No other mnemonic's handling changed: the new names appear only in the two
lowering arms, the fixture tracer and SCC evaluator, the generalized harness
assertion, and the three status rows. `resource.rs`, the decoder, `ir.rs`, the
tracer and EXEC/lane handling are untouched.
