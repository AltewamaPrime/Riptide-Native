command: cargo test --locked -p riptide-shader instruction_fixtures
date: 2026-12-06
host: Windows 11 x64 (DESKTOP-6E325B7), AMD Ryzen 7 7800X3D, NVIDIA RTX 5080, Rust 1.98.1, cargo 1.98.1; no GPU or title used
result: the s_bitreplicate_b64_b32 fixture passes with value 0x00000003 and value_hi 0xc0000000; a 32-bit-result mutation of the lowering fails it
title: s_bitreplicate_b64_b32 (#1083, claim #1089)

# s_bitreplicate_b64_b32 (#1083, claim #1089)

This entry records the offline proof for one scalar instruction. The decoder,
the IR and the encoding tables already name it and size its pair; only the
lowering arm and the fixture tracer's arithmetic were missing.

## Definition and citation

AMD, *"RDNA 1.0" Instruction Set Architecture Reference Guide*, 25 September
2020, section 12.3 "SOP1 Instructions", opcode 59, page 114 of 259, and section
5.7 "Bit-Wise Instructions", page 37 of 259:
<https://gpuopen.com/download/RDNA_Shader_ISA_25September2020.pdf>, checked
2026-12-06.

```text
for i in 0 ... 31 do
    D.u64[i * 2 + 0] = S0.u32[i]
    D.u64[i * 2 + 1] = S0.u32[i]
endfor
```

The instruction repeats each source bit twice, so source bit 0 is destination
bits 1:0 and source bit 31 is bits 63:62. It does not change SCC. Two of them
are the inverse of `s_quadmask_b64`.

The spec is `docs/specs/instructions/s_bitreplicate_b64_b32.md`.

## Operand widths

`crates/riptide-shader/src/gfx10/fields.rs:790` lists the mnemonic in
`salu_dwords` with `(2, 1, 1)`: the destination `SDST` is a two-dword scalar
pair `s[d:d+1]`, and the source `SSRC0` is one dword. The IR's `add_regs`
(`crates/riptide-shader/src/ir.rs:1967`) writes both destination dwords, and
`writes_scc` (`ir.rs:1906`) leaves the mnemonic out, matching SCC? = n.

The mnemonic ends in `_b32` because the source is 32-bit; the destination is a
64-bit pair. This is why the arm sits before the `wide` suffix test in
`Lower::sop`, which would otherwise miss it.

## Arm and fold

The lowering arm is at `crates/riptide-shader/src/emit/lower.rs:6949`:

- The source is split into its low and high 16 bits. Each half is spread with
  the mask sequence `0x00ff00ff`, `0x0f0f0f0f`, `0x33333333`, `0x55555555`,
  then ORed with itself shifted left by one. `Lower::bit_replicate16` at
  `lower.rs:7536` is the shared half.
- The low result goes to destination dword 0, the high result to dword 1.
- SCC is untouched, as the ISA says.

The fixture-only constant tracer at
`crates/riptide-shader/src/emit/instruction_fixtures.rs:459` evaluates the
same loop in `bitreplicate` (`instruction_fixtures.rs:622`) and returns dword
`half` of the 64-bit result for `value` and `value_hi`.

The mask sequence was checked over every 16-bit half-word against the direct
per-bit loop:

```text
> python -c "... spread vs direct over range(1 << 16) ..."
checked 65536 half-words, mismatches: 0
0x8000 -> c0000000, 0x0001 -> 00000003
```

## Fixture

`crates/riptide-shader/tests/fixtures/instructions/s_bitreplicate_b64_b32.txt`
sets `s0 = 0x80000001` with `s_mov_b32`, then executes
`s_bitreplicate_b64_b32 s[2:3], s0`:

| `value` | `value_hi` | SCC |
| --- | --- | --- |
| `0x00000003` | `0xc0000000` | untouched |

The expected pair rejects the plausible wrong readings:

- a 32-bit result would leave `value` as `0x80000001` and `value_hi` as `0`;
- copying the source into both halves would give
  `0x80000001_80000001`;
- a rotate or bit reverse moves source bit 31 and bit 0 somewhere other than
  destination bits 63:62 and 1:0.

Passing run:

```text
> cargo test --locked -p riptide-shader instruction_fixtures
running 1 test
test emit::instruction_fixtures::instruction_fixtures_match_their_expected_values ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 194 filtered out; finished in 0.01s
```

## Mutation proof: the 32-bit result

The arm was temporarily changed to pass the source through as the low dword
and zero as the high dword, the reading that produces a 32-bit result instead
of the replicated pair. The fixture failed at the lowered constant:

```text
> cargo test --locked -p riptide-shader instruction_fixtures
assertion `left == right` failed: .../s_bitreplicate_b64_b32.txt:1: lowering evaluated a different constant
  left: 2147483649
 right: 3
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 194 filtered out
```

`2147483649` is `0x80000001`, the source, where the fixture expects `0x3`.
The arm was restored and the passing run above was repeated.

## Gates

```text
> cargo fmt --all -- --check
(no output; exit 0)

> cargo clippy --locked -p riptide-shader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.15s
(clippy exit 0)

> cargo test --locked -p riptide-shader
test result: ok. 193 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 2.15s

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 172 entries, 0 stale

> python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 7 path(s); 0 problem(s)
```

## Scope

Changed:

- `docs/specs/instructions/s_bitreplicate_b64_b32.md` (new)
- `docs/specs/instructions/INDEX.md` (the new row and the lowered lines of the existing rows)
- `crates/riptide-shader/src/emit/lower.rs` (the arm and `bit_replicate16`)
- `crates/riptide-shader/src/emit/instruction_fixtures.rs` (the tracer arm and `bitreplicate`)
- `crates/riptide-shader/tests/fixtures/instructions/s_bitreplicate_b64_b32.txt` (new)
- `docs/evidence/2026-12-06/2026-12-06-bitreplicate64.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No other mnemonic's handling changed. The decoder, the IR, `resource.rs` and
`docs/glossary.md` are untouched.
