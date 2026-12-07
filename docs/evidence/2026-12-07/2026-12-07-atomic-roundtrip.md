command: cargo test --locked -p riptide-dxil --test roundtrip_atomic
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D and NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the writer-emitted addrspace(3) atomicrmw round-trips as Op::AtomicRmw and a 3-5 operand code-38 record returns the named TruncatedAtomicRmw error (the red-first loop fails at three operands; four and five take the same path); the SIToFP unit test is unchanged
title: Device-free atomicrmw round-trip and named 3-5 operand error (#762, claim #1341)

# Device-free atomicrmw round-trip and named 3-5 operand error (#762, claim #1341)

`crates/riptide-dxil/src/function.rs:392` decoded code 38 as `atomicrmw` only
when the record had six or more operands. A 3-5 operand record fell through to
the new-style `SIToFP` arm and consumed `[value, to_type]`, silently dropping
the remaining operands (`function.rs:413-429` after the change). A truncated
atomic could therefore decode as `Cast { op: 6, .. }` and lose the pointer
update.

The decoder now returns the named
`Error::TruncatedAtomicRmw(operand_count)` for 3-5 operands
(`function.rs:401-403`; the variant is at `crates/riptide-dxil/src/bitcode.rs:46-47`).
Six or more operands still take the `Op::AtomicRmw` arm, and the two-operand
`SIToFP` cast path is unchanged. A code-38 `SIToFP` record is expected to carry
two operands; a three-operand cast whose value is a forward reference cannot be
told apart by count alone and is treated as a truncated atomic, per the claim's
3-5 rule.

## Red first

With only the new guard removed (the error variant kept so the test compiles),
the 3-5 loop failed on its first iteration, three operands, which decoded as a
cast. Four and five operands take the same fall-through; the passing loop below
covers all three.

```text
> cargo test --locked -p riptide-dxil --test roundtrip_atomic a_three_to_five_operand_code_38_record_is_a_named_error

running 1 test
test a_three_to_five_operand_code_38_record_is_a_named_error ... FAILED

failures:

---- a_three_to_five_operand_code_38_record_is_a_named_error stdout ----

thread 'a_three_to_five_operand_code_38_record_is_a_named_error' (32556) panicked at crates\riptide-dxil\tests\roundtrip_atomic.rs:106:14:
a truncated atomic must not decode as SIToFP: FunctionBody { constants: ConstantTable { defs: [] }, value_base: 1, block_count: 1, blocks: [BasicBlock { phis: [], body: [0], term: Some(Ret(None)) }], insts: [Inst { value: Some(1), ty: Some(TyId(1)), op: Cast { op: 6, value: ValueRef { id: 0, declared: None }, to: TyId(1) } }, Inst { value: None, ty: None, op: Terminator }] }
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace


failures:
    a_three_to_five_operand_code_38_record_is_a_named_error

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s
```

## Passing run

The test loops over 3, 4 and 5 operands and asserts both the variant and its
message. The round-trip test builds a generic pointer, casts it to
`i32 addrspace(3)*`, and emits `atomic` plus `ret` through
`riptide-dxil-writer`; reading the bytes back must find `Op::AtomicRmw` with the
`add` opcode and the cast value as its pointer. It needs neither
`RIPTIDE_PSO526_DXIL` nor dxc.

```text
> cargo test --locked -p riptide-dxil --test roundtrip_atomic

running 2 tests
test a_three_to_five_operand_code_38_record_is_a_named_error ... ok
test addrspace3_atomicrmw_round_trips_through_the_writer ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

The SIToFP unit test `function::tests::decodes_a_new_style_sitofp_cast`
(`function.rs:868-894`) is untouched and still passes. The crate run passes 43
tests with 2 fixture-gated ignores; the 34-test library target includes the
SIToFP test.

## Scope

Changed:

- `crates/riptide-dxil/src/function.rs` (reject 3-5 operands with the named error)
- `crates/riptide-dxil/src/bitcode.rs` (the `TruncatedAtomicRmw` variant)
- `crates/riptide-dxil/tests/roundtrip_atomic.rs` (device-free round-trip and 3-5 operand rejection)
- `docs/evidence/2026-12-07/2026-12-07-atomic-roundtrip.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

The writer, the drop pass, other crates, game data and `.workspace` are
untouched. No GPU workload and no title launch were used.

Refs #762
Refs #1341
