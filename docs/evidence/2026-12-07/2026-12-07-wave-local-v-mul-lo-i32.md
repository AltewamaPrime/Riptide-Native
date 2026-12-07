command: cargo test --locked -p riptide-shader a_wave_total_scaled_by_the_signed_low_multiply_is_the_allocation_idiom -- --nocapture; cargo test --locked -p riptide-shader; cargo fmt --all -- --check; cargo clippy --locked -p riptide-shader --all-targets -- -D warnings; python tools/citation-check.py; python tools/anchor-check.py; python tools/payload-guard.py --diff-from upstream/master; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; git diff --check
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080, AMD Radeon(TM) Graphics; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the wave-local classifier accepts v_mul_lo_i32 as the signed alias of the low multiply; the red run refused the scaled wave total as data at offset 8, the green run keeps the exact allocation idiom, and the 225-passing, 11-ignored crate suite, fmt, clippy, citation, anchor, payload-guard and evidence checks pass
title: Accept v_mul_lo_i32 in the wave-local idiom (#1416, claim #1418)

# Accept v_mul_lo_i32 in the wave-local idiom (#1416, claim #1418)

The wave-local classifier's multiply rule accepted `s_mul_i32`, `v_mul_lo_u32`
and `v_mul_u32_u24` but not the signed low multiply. A console wave64 program
that scales its wave total with `v_mul_lo_i32` was therefore not the allocation
idiom, so `emit_inner` skipped the exact `local waves (idiom)` candidate and
fell through to the APPROXIMATE one. The rule at
`crates/riptide-shader/src/emit/lower.rs:948-955` now also names
`v_mul_lo_i32`.

## Definition and citation

AMD, *AMD GCN3 Instruction Set Architecture*, revision 1.1, "Differences
Between GCN Generation 2 and 3 Devices", "Removed Instructions", page xv of the
preface (PDF page 13),
<https://gpuopen.com/download/AMD_GCN3_Instruction_Set_Architecture_rev1.1.pdf>,
checked 2026-12-07 (recorded at
`docs/evidence/2026-12-07/2026-12-07-v-mul-lo-i32.md:20-27`):

```text
V_MUL_LO_I32  (it's functionally identical to V_MUL_LO_U32).
```

The repository already lowers the signed alias with `v_mul_lo_u32` in the
integer arm at `crates/riptide-shader/src/emit/lower.rs:11520-11534`: both
names read their two sources through `src()` and emit one `Bin::Mul`. `src()`
refuses integer `abs`/`neg` modifiers
(`crates/riptide-shader/src/emit/lower.rs:4452-4454`), so a modified signed
multiply is refused by every lowering path, including each local-waves
candidate. The classifier's rule reads only the operand kinds, so adding the
name does not add a modifier path: a modified alias may classify exact, and
the exact attempt then fails; the idiom-APPROXIMATE candidate is gated on the
classifier's false verdict and is skipped, and the any-mask candidate fails at
the same refusal. The outcome is an unsupported program, never a wrongly
lowered exact shader.

## Test

`crates/riptide-shader/src/emit/lower.rs:15062-15113` adds the wave64 fixture
and a classifier helper. The fixture is a console allocation idiom:

| Word | Instruction | Classifier meaning |
| --- | --- | --- |
| `0xBE82_107E` | `s_bcnt1_i32_b64 s2, exec` | the wave's lane count, `Wave::Total(AddU)` |
| `0xBE83_147E` | `s_ff1_i32_b64 s3, exec` | the wave's first lane, `Wave::First` |
| `0xD56B_0001 0x0001_0402` | `v_mul_lo_i32 v1, s2, 2` | the scaled total |
| `0x7D24_0003` | `v_cmpx_eq_i32 exec, s3, v0` | EXEC narrowed to the first lane |
| `0xE0C8_0000 0x8002_0100` | `buffer_atomic_add v1, off, s[8:11], 0` | the reservation, `Wave::Base` |

The test also runs the same words with only the multiply's opcode changed to
`v_mul_lo_u32` (`0xD569_0001`). That unsigned control passes before and after
the change, so the certified difference is the signed alias and not the shape
of the fixture.

## Red first

With the fixture in place and the rule still naming only the unsigned forms,
the unsigned control passed and the signed case failed at the multiply:

```text
> cargo test --locked -p riptide-shader a_wave_total_scaled_by_the_signed_low_multiply_is_the_allocation_idiom -- --nocapture

running 1 test

thread 'emit::lower::tests::a_wave_total_scaled_by_the_signed_low_multiply_is_the_allocation_idiom' (46376) panicked at crates\riptide-shader\src\emit\lower.rs:15104:9:
assertion `left == right` failed: the signed low multiply keeps the wave total
  left: Err((8, "a count or sum over the wave used as data"))
 right: Ok(())
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 235 filtered out; finished in 0.00s
```

Offset 8 is the `v_mul_lo_i32` word. The error is `TOTAL`
(`crates/riptide-shader/src/emit/lower.rs:805`): the total was read as data
because the multiply rule did not take the signed opcode.

## Passing run

```text
> cargo test --locked -p riptide-shader a_wave_total_scaled_by_the_signed_low_multiply_is_the_allocation_idiom -- --nocapture

running 1 test
test emit::lower::tests::a_wave_total_scaled_by_the_signed_low_multiply_is_the_allocation_idiom ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 235 filtered out; finished in 0.00s
```

The full crate run:

```text
> cargo test --locked -p riptide-shader
test result: ok. 225 passed; 0 failed; 11 ignored; 0 measured; 0 filtered out; finished in 2.15s
```

## Gates

```text
$ cargo fmt --all -- --check
(exit 0, no output)

$ cargo clippy --locked -p riptide-shader --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.50s
(clippy exit 0)

$ python tools/citation-check.py
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 454 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
(passed; recorded in the pull request)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
(passed; recorded in the pull request)

$ git diff --check
(exit 0, no output)
```

## Scope

Changed:

- `crates/riptide-shader/src/emit/lower.rs` (the alias in the classifier
  multiply rule and its wave64 test)
- `docs/evidence/2026-12-07/2026-12-07-wave-local-v-mul-lo-i32.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

Not changed: the lowering arm, any other instruction, the wave analyses,
other crates, game data, `AGENTS.md` and `.workspace`. No title launch and no
GPU workload were used.
