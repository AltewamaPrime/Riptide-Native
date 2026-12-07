command: set VICTORY_SHADER_CENSUS=1 && cargo test --locked -p riptide-shader hop_and_non_hop_modules_keep_a_census_row -- --nocapture
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; AMD Ryzen 7 7800X3D and NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the hop and non-hop modules both keep a census row for the container's final bitcode; the hop adds one alloca, store and load and no dx.op call; fmt, clippy and the 212-test crate suite pass
title: Record the shader census after the hop (#760, claim #1335)

# Record the shader census after the hop (#760, claim #1335)

## Root cause

`census::take` finds a row by matching the FNV of the bitcode the row was
recorded with against the bytes in the container
(`crates/riptide-shader/src/emit/bitcode/census.rs:85-93`). Before this
change, `Shader::finish` recorded the row with the pre-hop bytes and then
replaced those bytes with the #526 hop result. The pre-change code at base
`963160b` was:

```text
crates/riptide-shader/src/emit/shader.rs:920  let bitcode = self.m.write();
crates/riptide-shader/src/emit/shader.rs:921  census::note(&self.m, &bitcode);
crates/riptide-shader/src/emit/shader.rs:922  let bitcode = dependency_hop(&bitcode)...
```

Every module that took the hop therefore lost its census row.

## Change

`Shader::finish` now calls `dxil_part`, which hops first and records the
census with the bytes the container actually carries:

```text
crates/riptide-shader/src/emit/shader.rs:1046  fn dxil_part(m: &Module, bitcode: Vec<u8>, kind: u32) -> Vec<u8> {
crates/riptide-shader/src/emit/shader.rs:1047      let bitcode = super::workaround::dependency_hop(&bitcode).unwrap_or(bitcode);
crates/riptide-shader/src/emit/shader.rs:1048      super::bitcode::census::note(m, &bitcode);
```

The hop implementation (#759), the DXIL header, and every other emit path
are untouched.

## Test

`emit::shader::tests::hop_and_non_hop_modules_keep_a_census_row`
(`crates/riptide-shader/src/emit/shader.rs:1138`) builds two modules:

- hop: `dx.op.rawBufferLoad.f32` -> extract -> bitcast -> sub -> LDS atomic,
  which takes the #526 hop;
- non-hop: a constant -> LDS atomic, which does not.

For both it calls `dxil_part`, wraps the part in `container::build` the way
`HostShader::dxil` wraps it, asserts `census::take(&container)` returns a row,
and checks the row's total against the parsed pre-hop instruction count. The
row's counts describe the pre-hop module, as the `dxil_part` comment says; the
test's count assertions are what prove the hop adds no `dx.op` call. For the
hop case it also asserts the final module has exactly three more instructions
(the added alloca, store and load), that the call count does not change, and
that the `buffer_load` census count stays at one. That is the `dx.op` count
check: the hop adds memory operations, not a `dx.op` call.

The test calls the `#[cfg(test)]` thread-local `census::enable_for_test`
(`crates/riptide-shader/src/emit/bitcode/census.rs:79`), the same test-only
override pattern `shader.rs` already uses for `RAW_VIEWS_HERE`. CI does not set
`VICTORY_SHADER_CENSUS`, so this keeps the regression test running in the
normal suite. The recorded command below also sets the environment variable
as the acceptance asks.

## Red first

With the test present and the note still before the hop:

```text
> set VICTORY_SHADER_CENSUS=1 && cargo test --locked -p riptide-shader hop_and_non_hop_modules_keep_a_census_row -- --nocapture
thread 'emit::shader::tests::hop_and_non_hop_modules_keep_a_census_row' (35700) panicked at crates\riptide-shader\src\emit\shader.rs:1167:36:
hop=true: no census row for the final container
test emit::shader::tests::hop_and_non_hop_modules_keep_a_census_row ... FAILED

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 222 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p riptide-shader --lib`
```

The non-hop case passed in the same run; only the hop module lost its row.

## Passing run

```text
> set VICTORY_SHADER_CENSUS=1 && cargo test --locked -p riptide-shader hop_and_non_hop_modules_keep_a_census_row -- --nocapture
test emit::shader::tests::hop_and_non_hop_modules_keep_a_census_row ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 222 filtered out; finished in 0.00s
```

## Gates

```text
> set VICTORY_SHADER_CENSUS=1 && cargo test --locked -p riptide-shader
test emit::shader::tests::hop_and_non_hop_modules_keep_a_census_row ... ok
test result: ok. 212 passed; 0 failed; 11 ignored; 0 measured; 0 filtered out; finished in 2.13s

> cargo fmt --all -- --check
(no output; exit 0)

> cargo clippy --locked -p riptide-shader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.21s

> python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

> python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 421 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing

> python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 4 path(s); 0 problem(s)
```

## Scope

Changed:

- `crates/riptide-shader/src/emit/shader.rs` (the DXIL part helper, the note
  order, and its unit test)
- `crates/riptide-shader/src/emit/bitcode/census.rs` (a `#[cfg(test)]`
  thread-local enable hook only; the counting code is unchanged)
- `docs/evidence/2026-12-07/2026-12-07-census-after-hop.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

The hash lookup was already correct, only the recording side used stale
bytes. The hop implementation, other emit paths, other crates, game data and
`.workspace` are untouched. No title or GPU workload was started.

Refs #760
Refs #1335
