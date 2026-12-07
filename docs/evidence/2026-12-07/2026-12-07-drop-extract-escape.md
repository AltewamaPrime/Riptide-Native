command: cargo test --locked -p riptide-dxil --test drop_group rejects_a_dropped_extract_that_still_has_users -- --nocapture
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D and NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the call -> extract -> add module returns the named escape error; the crate suite and fmt/clippy/citation/anchor/payload/evidence gates pass; the fixture-gated drop_group test skips because RIPTIDE_PSO526_DXIL is not set
title: Reject a dropped extract whose result survives (#761, claim #1336)

# Reject a dropped extract whose result survives (#761, claim #1336)

`drop_calls_window` selected every `extractvalue` of a dropped call's result
(`crates/riptide-dxil/src/pass.rs:100-109`) but the escape check after the drop
walked only `call_results` (`pass.rs:137-148` on the base; now `pass.rs:145-164`).
A non-float extract result that fed a surviving instruction was therefore
removed while its user stayed, and `lower_with` failed later with `UnknownValue`.
The pass now records the selected extract results and runs the same named escape
check over them.

## Red first

The new synthetic body is `call @test.call -> extract 0 -> add`; the add reads
the extracted `i32`, so no float fallback exists. With the extract check
temporarily removed from the final code, `drop_calls` returned `Ok(2)` and the
test's `expect_err` failed. The temporary removal also produced an unused
variable warning, which the final code does not have.

```text
> cargo test --locked -p riptide-dxil --test drop_group rejects_a_dropped_extract_that_still_has_users -- --nocapture
running 1 test

thread 'rejects_a_dropped_extract_that_still_has_users' (37872) panicked at crates\riptide-dxil\tests\drop_group.rs:35:49:
the surviving add must be rejected: 2
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
test rejects_a_dropped_extract_that_still_has_users ... FAILED

failures:
    rejects_a_dropped_extract_that_still_has_users

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
```

## Passing run

The test asserts the existing named error exactly:
`the dropped result 3 escapes the selected group`. A second synthetic case with
a `float` extract and one module float constant covers the float-fallback path
the fixture relies on: the surviving add is rewritten to the float fallback, the
pass returns `Ok(2)` instead of rejecting it, and `lower_with` re-emits the
module. It does not run the container fixture; that remains UNVERIFIED below.

```text
> cargo test --locked -p riptide-dxil --test drop_group -- --nocapture
running 3 tests
test drop_group_roundtrips_and_removes_the_calls ... ignored, requires RIPTIDE_PSO526_DXIL
test replaces_a_dropped_float_extract_that_still_has_users ... ok
test rejects_a_dropped_extract_that_still_has_users ... ok

test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## Fixture gate

`RIPTIDE_PSO526_DXIL` is not set in this environment, so the real container run
is **UNVERIFIED** here. The ignored test still compiles and its skip path runs:

```text
> cargo test --locked -p riptide-dxil --test drop_group -- --ignored --nocapture
running 1 test
skip: RIPTIDE_PSO526_DXIL is not set
test drop_group_roundtrips_and_removes_the_calls ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
```

The expectations are unchanged: the full-group run still drops `GROUP`, the
window still asserts `dropped == 2` (one load and one extract), and
`drop_calls_window` still returns `selected.len()`. The new check only rejects a
result without a float replacement that a surviving instruction still reads.
Any float extract with a surviving user takes the existing fallback path, which
the passing float-replacement test covers. The fixture's previous green
`lower_with` runs (full group and window) could not have contained a surviving
non-float extract result, because that is the `UnknownValue` this change now
rejects earlier.

## Gates

```text
> cargo test --locked -p riptide-dxil
unittests src\lib.rs: test result: ok. 34 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests\drop_group.rs: test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
tests\random.rs: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests\random_transform.rs: test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
tests\roundtrip_pc.rs: test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
tests\use_before_definition.rs: test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
Doc-tests riptide_dxil: test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

> cargo fmt --all -- --check
(no output; exit 0)

> cargo clippy --locked -p riptide-dxil --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.38s
(clippy exit 0)

> python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

> python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 421 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

> python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 4 path(s); 0 problem(s)

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
```

## Scope

Changed:

- `crates/riptide-dxil/src/pass.rs` (track and check extract results)
- `crates/riptide-dxil/tests/drop_group.rs` (the synthetic escape and float-replacement cases)
- `docs/evidence/2026-12-07/2026-12-07-drop-extract-escape.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

The writer, decoder, other DXIL passes and other crates are untouched. No game
data or GPU workload was used.

Refs #761
Refs #1336
