command: cargo test --locked -p riptide-shader instruction_fixtures
date: 2026-12-06
host: Windows 11 x64 (DESKTOP-6E325B7), Rust 1.98.1, cargo 1.98.1; no GPU or title used
result: both seed fixtures pass, each fails when its value is mutated, and the fixture guard rejects container magic with a named code
title: Instruction-fixture harness and spec index (#1026, claim #1031)

# Instruction-fixture harness and spec index (#1026, claim #1031)

This entry records the offline proof for the single-instruction fixture
harness, the two seed fixtures, the spec index and the payload-guard
extension. No decoder or lowering code changed.

## What was added

- `crates/riptide-shader/src/emit/instruction_fixtures.rs`, declared by
  `#[cfg(test)] mod instruction_fixtures;` in
  `crates/riptide-shader/src/emit/mod.rs`.
- `crates/riptide-shader/tests/fixtures/instructions/s_mov_b32.txt` and
  `s_bfe_u32.txt`.
- `docs/specs/instructions/INDEX.md`.
- Fixture checks in `tools/payload-guard.py` and their cases in
  `tools/payload-guard.test.py`.

The harness decodes each `words:` program, asserts the instruction under test
is the file's mnemonic and its SP3 text, traces its destination to a constant
at the IR, checks SCC, and only then asserts that `lower::lower` returns `Ok`.
A wrong `value:` therefore fails before the DXIL constant fold can hide it.

## Seed fixtures

`s_mov_b32.txt`:

```text
case
words: be850385 bf810000
text:  s_mov_b32 s5, 5
value: 0x00000005
scc:   untouched
```

`s_bfe_u32.txt` (the setup `s_mov_b32 s6, 0x00040001` puts offset 1 and width 4
in the control word; `0x12345678 >> 1 & 0xF == 0xC`):

```text
case
words: be8603ff 00040001
words: 938506ff 12345678
words: bf810000
text:  s_bfe_u32 s5, lit(0x12345678), s6
value: 0x0000000C
scc:   nonzero
```

## Passing run

```text
> cargo test --locked -p riptide-shader instruction_fixtures
running 1 test
test emit::instruction_fixtures::instruction_fixtures_match_their_expected_values ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 189 filtered out
```

## Mutation proof: `s_mov_b32` value 5 -> 6

```text
assertion `left == right` failed: .../tests/fixtures/instructions/s_mov_b32.txt:1: destination traced to a different constant
  left: 5
 right: 6

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 189 filtered out
```

The fixture was restored to `0x00000005` after this run.

## Mutation proof: `s_bfe_u32` value 0xC -> 0xD

```text
assertion `left == right` failed: .../tests/fixtures/instructions/s_bfe_u32.txt:1: destination traced to a different constant
  left: 12
 right: 13

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 189 filtered out
```

The fixture was restored to `0x0000000C`; the passing run above follows both
restores.

## Payload-guard

Self-tests, including the four fixture rules:

```text
> python tools/payload-guard.test.py
Ran 23 tests in 3.392s

OK
```

The two seed fixtures pass the guard:

```text
> python tools/payload-guard.py crates/riptide-shader/tests/fixtures/instructions/s_mov_b32.txt crates/riptide-shader/tests/fixtures/instructions/s_bfe_u32.txt
payload-guard: checked 2 path(s); 0 problem(s)
```

A temporary `_magic_probe.txt` under the fixture prefix containing `DXBC` is
rejected with the named code (the probe was deleted after the run):

```text
> python tools/payload-guard.py crates/riptide-shader/tests/fixtures/instructions/_magic_probe.txt
PAYLOAD_GUARD_FIXTURE_MAGIC: crates/riptide-shader/tests/fixtures/instructions/_magic_probe.txt: contains DXBC magic b'DXBC' under crates/riptide-shader/tests/fixtures/instructions/
payload-guard: checked 1 path(s); 1 problem(s)
```

## Full crate suite and clippy

```text
> cargo test --locked -p riptide-shader
test result: ok. 188 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 2.23s

> cargo clippy --locked -p riptide-shader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.09s
```

## Repository gates

```text
> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 172 entries, 0 stale
```

## Scope

Only the files listed in the claim changed. The decoder
(`crates/riptide-shader/src/gfx10/`) and the lowering
(`crates/riptide-shader/src/emit/lower.rs`) are untouched.
