command: cargo build --locked -p riptide-shader; cargo test --locked -p riptide-shader; cargo test --locked -p riptide-render --bin native_pack fingerprint_parts_matches_the_real_fingerprint_layout; cargo fmt --all -- --check; cargo clippy --locked -p riptide-shader --all-targets -- -D warnings
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D and NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the pre-fix scan emitted the empty FNV seed and an empty VICTORY_SHADER_SWITCHES with exit 0; after the fix the same absent source directory fails the build with SHADER-SOURCES: cannot read <path>: <error> (exit 101), while the normal build emits the full switch list including VICTORY_SHADER_CENSUS; the shader and native_pack tests, fmt and clippy pass
title: Fail the shader build loudly on unreadable sources (#1358, claim #1359)

# Fail the shader build loudly on unreadable sources (#1358, claim #1359)

`crates/riptide-shader/build.rs` treated a failed `read_dir` as an empty tree and
a failed `read` as empty bytes. A scan of a missing directory therefore emitted
the empty FNV seed as `VICTORY_SHADER_SOURCE_HASH` and an empty
`VICTORY_SHADER_SWITCHES` with a successful build. That is the silent path
recorded in the [wave-cap evidence](2026-12-07-unknown-vendor-wave-cap-reset.md),
where the same empty list failed `native_pack`'s
`fingerprint_parts_matches_the_real_fingerprint_layout`.

## Design

`src/build_scan.rs` now owns only the source walk. `build.rs` mounts it with
`#[path = "src/build_scan.rs"]`, and `lib.rs` compiles it only under `cfg(test)`.
The FNV lanes, the sort, the switch scan and both cargo directives stay in
`build.rs`, so the fingerprint algorithm is unchanged. The extraction exists so
the absent and empty tree paths have tests: a build script is not a test target,
and a `#[cfg(test)]` module inside it would never run under `cargo test`.

The issue and claim give `RIPTIDE_SHADER_CENSUS` as the example switch. No such
variable exists in this tree; the translator reads `VICTORY_SHADER_CENSUS`
(`crates/riptide-shader/src/emit/bitcode/census.rs:73`), so the test and this
evidence use the real name.

## Silent path before the fix

With `build.rs` temporarily joining `src-absent-repro-1358` instead of `src`,
the build finished and wrote:

```text
> cargo build --locked -p riptide-shader

   Compiling riptide-shader v0.0.0 (C:\Users\Usuario\.local\share\opencode\worktree\e1240148c0a407295c60373ecfdd7f06b713d925\fix-1358-shader-build-fail\crates\riptide-shader)
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 10.80s

EXIT=0
```

The build script output file under `target/debug/build/riptide-shader-*/output`
held:

```text
cargo:rerun-if-changed=src
cargo:rerun-if-changed=Cargo.toml
cargo:rustc-env=VICTORY_SHADER_SOURCE_HASH=cbf29ce48422232584222325cbf29ce4
cargo:rustc-env=VICTORY_SHADER_SWITCHES=
```

`cbf29ce48422232584222325cbf29ce4` is the two FNV offset bases with no input.

## Named failure after the fix

With the same absent-directory mutation, the build now stops:

```text
> cargo build --locked -p riptide-shader

error: failed to run custom build command for `riptide-shader v0.0.0 (C:\Users\Usuario\.local\share\opencode\worktree\e1240148c0a407295c60373ecfdd7f06b713d925\fix-1358-shader-build-fail\crates\riptide-shader)`
Caused by:
  process didn't exit successfully: `C:\Users\Usuario\.local\share\opencode\worktree\e1240148c0a407295c60373ecfdd7f06b713d925\fix-1358-shader-build-fail\target\debug\build\riptide-shader-8bd26489e99a7dad\build-script-build` (exit code: 101)
  --- stderr
  thread 'main' (39296) panicked at crates\riptide-shader\build.rs:27:65:
  SHADER-SOURCES: cannot read C:\Users\Usuario\.local\share\opencode\worktree\e1240148c0a407295c60373ecfdd7f06b713d925\fix-1358-shader-build-fail\crates\riptide-shader\src-absent-repro-1358: El sistema no puede encontrar la ruta especificada. (os error 3)
  note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

EXIT=101
```

The mutation was reverted:

```text
> Select-String -Path crates/riptide-shader/build.rs -Pattern 'let src ='

crates\riptide-shader\build.rs:24:    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
```

## Red first

`src/build_scan.rs` first carried the old walk unchanged, behind the new
signature. The failure tests failed on `unwrap_err()` because the walk still
returned `Ok(())`:

```text
> cargo test --locked -p riptide-shader build_scan::tests

running 3 tests
test build_scan::tests::an_empty_source_directory_is_a_named_error ... FAILED
test build_scan::tests::an_absent_source_directory_is_a_named_error ... FAILED
test build_scan::tests::finds_nested_rust_sources_and_ignores_other_files ... ok

thread 'build_scan::tests::an_empty_source_directory_is_a_named_error' panicked at crates\riptide-shader\src\build_scan.rs:57:46:
called `Result::unwrap_err()` on an `Ok` value: ()
thread 'build_scan::tests::an_absent_source_directory_is_a_named_error' panicked at crates\riptide-shader\src\build_scan.rs:46:49:
called `Result::unwrap_err()` on an `Ok` value: ()

test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured; 228 filtered out; finished in 0.00s
```

After the error handling was added, `cargo test --locked -p riptide-shader
build_` passed the four then-current tests: the three scan tests and the
build-output switch test. A later review follow-up added the `read_error`
formatting test, so the final scan module has four tests.

## Normal build

After the revert, `cargo test --locked -p riptide-shader` reran the build script.
The output file under `target/debug/build/riptide-shader-*/output` held:

```text
cargo:rustc-env=VICTORY_SHADER_SOURCE_HASH=f41a90a0ee2e4d0ed26bbb5863d4c493
cargo:rustc-env=VICTORY_SHADER_SWITCHES=VICTORY_BVH_BOUNDS,VICTORY_BVH_FENCES,VICTORY_DESC_WHY,VICTORY_EARLY_DEPTH,VICTORY_F16_NEAREST,VICTORY_FILTER_3D,VICTORY_FIRSTLANE_OWN,VICTORY_FIRST_HALF,VICTORY_FOLD_DUMP,VICTORY_FORMS,VICTORY_GROUP_SYNC,VICTORY_HELPER_OWN,VICTORY_HOST_FLOAT,VICTORY_LDS_BOUNDS,VICTORY_LDS_FIRST_INIT,VICTORY_LDS_LOOP_ATOMICS,VICTORY_LOOPS_WAVE,VICTORY_MESH_OUTPUT_STRICT,VICTORY_RDNA_FLOAT,VICTORY_SHADER_CENSUS,VICTORY_SHADER_LOOP_LIMIT,VICTORY_SHADER_OPT,VICTORY_SHADER_SOURCE_HASH,VICTORY_SHADER_SWITCHES,VICTORY_STRICT_JOINS,VICTORY_WATER_ALL_WRITE,VICTORY_WATER_LOCAL_PLAIN,VICTORY_WATER_TILE_APPEND,VICTORY_WAVE_DEEP_SKIPS,VICTORY_WAVE_FOLDED,VICTORY_WAVE_FOLDED_ONLY,VICTORY_WAVE_FOLDED_SKIP,VICTORY_WAVE_LOCAL,VICTORY_WAVE_OWN_BITS,VICTORY_WAVE_WHY,VICTORY_WAVE_WIDE
```

`build_output_tests::the_build_script_emits_a_known_translator_switch` asserts
the list is non-empty and contains `VICTORY_SHADER_CENSUS`.

## The census sentinel is not self-satisfying

`src/lib.rs` is under `src`, so `build.rs` scans the test source too. The test
now spells both switch names with `concat!`; otherwise its own
`"VICTORY_SHADER_CENSUS"` literal would keep the assertion green even when a
real source read was swallowed. A temporary mutation that returned empty bytes
for `emit/bitcode/census.rs` made the test fail:

```text
> cargo test --locked -p riptide-shader the_build_script_emits_a_known_translator_switch

test build_output_tests::the_build_script_emits_a_known_translator_switch ... FAILED

thread 'build_output_tests::the_build_script_emits_a_known_translator_switch' (34200) panicked at crates\riptide-shader\src\lib.rs:69:9:
census switch missing from VICTORY_BVH_BOUNDS,VICTORY_BVH_FENCES,VICTORY_DESC_WHY,VICTORY_EARLY_DEPTH,VICTORY_F16_NEAREST,VICTORY_FILTER_3D,VICTORY_FIRSTLANE_OWN,VICTORY_FIRST_HALF,VICTORY_FOLD_DUMP,VICTORY_FORMS,VICTORY_GROUP_SYNC,VICTORY_HELPER_OWN,VICTORY_HOST_FLOAT,VICTORY_LDS_BOUNDS,VICTORY_LDS_FIRST_INIT,VICTORY_LDS_LOOP_ATOMICS,VICTORY_LOOPS_WAVE,VICTORY_MESH_OUTPUT_STRICT,VICTORY_RDNA_FLOAT,VICTORY_SHADER_LOOP_LIMIT,VICTORY_SHADER_OPT,VICTORY_SHADER_SOURCE_HASH,VICTORY_SHADER_SWITCHES,VICTORY_STRICT_JOINS,VICTORY_WATER_ALL_WRITE,VICTORY_WATER_LOCAL_PLAIN,VICTORY_WATER_TILE_APPEND,VICTORY_WAVE_DEEP_SKIPS,VICTORY_WAVE_FOLDED,VICTORY_WAVE_FOLDED_ONLY,VICTORY_WAVE_FOLDED_SKIP,VICTORY_WAVE_LOCAL,VICTORY_WAVE_OWN_BITS,VICTORY_WAVE_WHY,VICTORY_WAVE_WIDE
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 232 filtered out; finished in 0.00s
```

The mutation was reverted; the same test then passed:

```text
test build_output_tests::the_build_script_emits_a_known_translator_switch ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 232 filtered out; finished in 0.00s
```

## Upstream merge

`upstream/master` moved from `6668785` to `94f74d9` before the push, so the
branch merged it rather than rebasing. The merge brought #1236's CI files and
evidence; this change does not touch them. `docs/evidence/INDEX.md` was
regenerated after the merge (366 entries) and every gate below was rerun on the
merged tree.

## Tests and gates

```text
> cargo test --locked -p riptide-shader

running 233 tests
test build_output_tests::the_build_script_emits_a_known_translator_switch ... ok
test build_scan::tests::a_read_error_names_the_path_and_the_os_error ... ok
test build_scan::tests::an_empty_source_directory_is_a_named_error ... ok
test build_scan::tests::an_absent_source_directory_is_a_named_error ... ok
test build_scan::tests::finds_nested_rust_sources_and_ignores_other_files ... ok
test result: ok. 222 passed; 0 failed; 11 ignored; 0 measured; 0 filtered out; finished in 2.15s
```

The 11 ignored library tests are the existing benchmark, WIP lowering and
env-gated captured-record cases. The separate `dependency_hop` integration test
is also ignored; it requires `RIPTIDE_526_CONTAINER` and dxc.

```text
> cargo test --locked -p riptide-render --bin native_pack fingerprint_parts_matches_the_real_fingerprint_layout

running 1 test
test tests::fingerprint_parts_matches_the_real_fingerprint_layout ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 40 filtered out; finished in 0.00s
```

```text
> cargo fmt --all -- --check

EXIT=0
```

```text
> cargo clippy --locked -p riptide-shader --all-targets -- -D warnings

    Finished `dev` profile [unoptimized + debuginfo] target(s) in 4.65s
EXIT=0
```

```text
> python tools/payload-guard.py --diff-from upstream/master

payload-guard: checked 5 path(s); 0 problem(s)
EXIT=0
```

```text
> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict

checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
EXIT=0
```

```text
> python tools/citation-check.py

citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
EXIT=0
```

```text
> python tools/anchor-check.py

anchor-check: checked 50 anchor link(s) in 434 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
EXIT=0
```

```text
> git diff --check

EXIT=0
```

```text
> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict

docs/evidence/INDEX.md is up to date
EXIT=0
```

```text
> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict

checked 366 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale
EXIT=0
```

## Review follow-up

An independent reviewer found that the build-output test's own literals were
scanned by `build.rs`, so the census assertion could pass after a swallowed
read. The test now splits the names with `concat!`, and the empty-`census.rs`
mutation above proves it fails. The reviewer also flagged the red-first filter
wording and the ignored-test count; both are corrected here. The `read_error`
formatting test is part of the same follow-up. The branch keeps the feature
commit, the required upstream merge and this evidence follow-up; no rebase or
force-push was used.
