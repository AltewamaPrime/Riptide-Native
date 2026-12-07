command: cargo test --locked -p riptide-shader
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D and NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the #526 hop stores immediately before its load in the atomic block on every path, types an i64 slot from an i64 atomic, and returns a logged SHADER-HOP error instead of the unhopped module; the crate passes 216 tests with 11 ignored, and the dependency_hop fixture is UNVERIFIED because no container or dxc is available

# Volatile-hop hardening (#759, claim #1348)

ADR 0029 accepted the volatile private hop as a temporary #526 workaround and
listed three implementation defects: the store is placed in one predecessor
while the load runs in the merge block, the slot is hard-coded to `i32`, and
`dxil_part` falls back to the unhopped bytes on a failed hop
(`docs/decisions/0029-volatile-hop-526.md:290-302`; the old code was
`crates/riptide-shader/src/emit/workaround.rs:66-80`,
`crates/riptide-shader/src/emit/workaround.rs:45`,
`crates/riptide-shader/src/emit/shader.rs:1047`). This change hardens those
three points without removing or widening the pass.

## What changed

- `crates/riptide-shader/src/emit/workaround.rs:37-42` returns
  `Result<Option<Vec<u8>>, HopError>`: `Ok(None)` still means the #526 shape is
  absent, while a recognised shape that cannot be hopped or re-emitted is an
  error.
- `crates/riptide-shader/src/emit/workaround.rs:19-32` names the error
  `SHADER-HOP` for every variant, including the re-emission failure.
- `crates/riptide-shader/src/emit/workaround.rs:94-106` takes the slot's element
  type from the atomic value and compares it structurally with the atomic's
  result type (duplicate type records are not a mismatch). An i64 atomic
  therefore gets an i64 alloca, i64 store and i64 load; the #526 i32 case keeps
  i32. The re-emission writer fixes load/store/alloca alignment at 4 bytes
  (`crates/riptide-dxil-writer/src/lib.rs:1046-1059`), and the hop carries that
  value (`workaround.rs:156-159`).
- `crates/riptide-shader/src/emit/workaround.rs:195-200` inserts the store and
  the load together immediately before the atomic in the atomic's own block.
  Every path into that block executes the store before the load; no single
  predecessor is chosen and no multi-predecessor decline is needed.
- `crates/riptide-shader/src/emit/workaround.rs:44-52` logs a named
  `SHADER-HOP: ...` line when the hop fails.
- `crates/riptide-shader/src/emit/shader.rs:1046-1078` threads the hop result
  through `dxil_part`/`hop_bitcode`; a recognised failure returns
  `ShaderError::Malformed("SHADER-HOP: ...")` instead of `unwrap_or(bitcode)`.
  `Shader::finish` (`shader.rs:566-567`) and its callers
  (`crates/riptide-shader/src/emit/lower.rs:3106`,
  `crates/riptide-shader/src/emit/rect.rs:243`) propagate that error.
- `crates/riptide-shader/src/emit/shader.rs:1087-1099` proves the caller turns a
  hop failure into the named error rather than the unhopped bytes.
- `docs/decisions/0029-volatile-hop-526.md` carries an amendment recording the
  hardened placement, type, alignment and error behaviour; the decision to keep
  the hop is unchanged.

The ignored fixture in `crates/riptide-shader/tests/dependency_hop.rs` is
untouched.

## Red first

The two behavioural tests were added against the old implementation. The
two-predecessor test (then named `..._or_declines`, later tightened to require
the hop and assert the atomic operand) failed because the store sat in one
predecessor, and the i64 test failed because the slot stayed `i32`:

```text
> cargo test --locked -p riptide-shader workaround::tests -- --nocapture

running 2 tests
thread 'emit::workaround::tests::a_two_predecessor_atomic_stores_before_its_load_or_declines' panicked at crates\riptide-shader\src\emit\workaround.rs:298:9:
the store must sit immediately before the load in the atomic's block
test emit::workaround::tests::a_two_predecessor_atomic_stores_before_its_load_or_declines ... FAILED

thread 'emit::workaround::tests::an_i64_atomic_gets_an_i64_slot' panicked at crates\riptide-shader\src\emit\workaround.rs:344:9:
assertion `left == right` failed: the i64 atomic needs an i64 slot
  left: Some(Integer(32))
 right: Some(Integer(64))
test emit::workaround::tests::an_i64_atomic_gets_an_i64_slot ... FAILED

test result: FAILED. 0 passed; 2 failed; 0 ignored; 0 measured; 223 filtered out
```

The forced-failure test then failed to compile because the fallible hop entry
point did not exist yet:

```text
error[E0425]: cannot find function `hop` in this scope
   --> crates\riptide-shader\src\emit\workaround.rs:372:21
372 |         let error = hop(&mut module).expect_err("the hop must not fall back");
    |                     ^^^ not found in this scope
```

## Passing run

```text
> cargo test --locked -p riptide-shader workaround::tests -- --nocapture

running 4 tests
SHADER-HOP: the hopped module does not re-emit: converter does not support extractelement
test emit::workaround::tests::a_failed_re_emission_is_a_named_shader_hop_error ... ok
test emit::workaround::tests::a_duplicate_structural_type_id_is_not_a_mismatch ... ok
test emit::workaround::tests::a_two_predecessor_atomic_stores_before_its_load ... ok
test emit::workaround::tests::an_i64_atomic_gets_an_i64_slot ... ok

test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 224 filtered out
```

The two-predecessor and i64 tests also assert that the atomic's value operand
is the hoisted load's value, so placement and typing cannot pass while the
dependency stays direct. The forced-failure test takes the captured log line
and asserts it starts with `SHADER-HOP`.

The caller test passes as well:

```text
> cargo test --locked -p riptide-shader emit::shader::tests -- --nocapture

running 2 tests
test emit::shader::tests::a_failed_hop_is_a_named_error_not_the_unhopped_module ... ok
test emit::shader::tests::hop_and_non_hop_modules_keep_a_census_row ... ok

test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 225 filtered out
```

The full crate run passes:

```text
> cargo test --locked -p riptide-shader

test result: ok. 217 passed; 0 failed; 11 ignored; 0 measured; 0 filtered out
```

`cargo fmt --all -- --check` and
`cargo clippy --locked -p riptide-shader --all-targets -- -D warnings` both exit
0.

## The ignored fixture

`the_atomic_operand_hops_through_a_volatile_private_slot` is still ignored and
still compiles (`crates/riptide-shader/tests/dependency_hop.rs:12-56`). It was
not run: `RIPTIDE_526_CONTAINER` and `RIPTIDE_DXC` are unset on this host, and
the repository carries no title container. Its translation check is therefore
**UNVERIFIED** here; the device-free tests above exercise the same hop shape
through parsed and re-emitted bitcode.

## Scope

Changed:

- `crates/riptide-shader/src/emit/workaround.rs` (fallible hop, named error,
  atomic-block store placement, typed slot, tests)
- `crates/riptide-shader/src/emit/shader.rs` (fallible hop call, error
  propagation, caller test)
- `crates/riptide-shader/src/emit/lower.rs` and
  `crates/riptide-shader/src/emit/rect.rs` (propagate `Shader::finish`'s error;
  two call-site lines)
- `docs/decisions/0029-volatile-hop-526.md` (amendment recording the hardened
  implementation; the decision is unchanged)
- `docs/evidence/2026-12-07/2026-12-07-volatile-hop-hardening.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

The hop is not removed, the 16-key `#854` limit and other shader paths are
untouched, and no game data, `.workspace`, `AGENTS.md` or `riptide-loader` file
was changed. No GPU workload and no title launch were used.

Refs #759
Refs #1348
