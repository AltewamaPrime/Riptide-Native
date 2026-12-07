command: cargo test --locked -p riptide-pack
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; NVIDIA GeForce RTX 5080 and AMD Radeon(TM) Graphics; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: The new round-trip test passes for every stage name, mixed and lower case, and rejects unknown and empty input; it fails under the issue's equality mutation; the crate suite, fmt, clippy and repository checks pass
title: Round-trip every pack stage name through from_name (#1239, claim #1360)

# Round-trip every pack stage name through from_name (#1239, claim #1360)

`Stage::name` (`crates/riptide-pack/src/lib.rs:82-94`) is the stable short name
used by the manifest and the lookup CLI, `Stage::ALL`
(`crates/riptide-pack/src/lib.rs:70-80`) lists the eight stages in wire order,
and `Stage::from_name` (`crates/riptide-pack/src/lib.rs:100-105`) is the only
parser for a manifest/CLI row. A typo in a name or a missing `ALL` entry would
make `native_pack --merge-manifest` silently drop rows. Issue #1239 and claim
#1360 ask for the missing round-trip test; there was no `from_name` reference
under `crates/riptide-pack/tests/`.

## Change

Test only, in `crates/riptide-pack/src/lib.rs:674-698`. For every stage in
`Stage::ALL`, the test parses the exact `name()`, a mixed-case form (`Vs`,
`Ps`, ...), and the lowercase form and asserts that each returns the same
stage. It then asserts that `Stage::from_name("")` and
`Stage::from_name("XX")` are `None`.

No production change was needed: `eq_ignore_ascii_case`
(`crates/riptide-pack/src/lib.rs:104`) already provides the case-insensitive
match, and `ALL` covers every variant. The issue's mutation is the red
demonstration.

## Red: the issue's mutation

The test covers existing behavior, so its first run passed. The red proof is
the acceptance mutation: temporarily replacing the case-insensitive
comparison with exact equality,

```rust
.find(|stage| stage.name() == name)
```

The focused test then failed on the mixed-case assertion at
`crates/riptide-pack/src/lib.rs:685`, exit 101:

```powershell
cargo test --locked -p riptide-pack stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty -- --nocapture
```

```text
running 1 test
thread 'tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty' (37008) panicked at crates\riptide-pack\src\lib.rs:685:13:
assertion `left == right` failed: Vs must parse to Vs
  left: None
 right: Some(Vs)
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
test tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty ... FAILED

failures:
    tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p riptide-pack --lib`
```

The comparison was reverted to `eq_ignore_ascii_case`, and `git diff`
against `upstream/master` shows only the test addition.

## Green

With the parser restored, the focused test passes:

```powershell
cargo test --locked -p riptide-pack stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty
```

```text
running 1 test
test tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
```

## Full crate suite

The crate suite exits 0. These are all of its `test result:` lines.

```powershell
cargo test --locked -p riptide-pack
```

```text
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.11s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## Formatting and lints

```powershell
cargo fmt --all -- --check
cargo clippy --locked -p riptide-pack --all-targets -- -D warnings
```

```text
FMT_EXIT=0
CLIPPY_EXIT=0
```

## Repository checks

The index is regenerated from the new entry, then checked together with the
citation, anchor and payload gates.

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
python tools/citation-check.py
python tools/anchor-check.py
```

```text
wrote docs/evidence/INDEX.md (365 entries; 0 missing dates)
docs/evidence/INDEX.md is up to date
checked 365 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 50 anchor link(s) in 433 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
```

After the commit, the changed-entry and payload gates read the committed diff:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
python tools/payload-guard.py --diff-from upstream/master
```

```text
payload-guard: checked 3 path(s); 0 problem(s)
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
```

## Correction

The rationale above repeats issue #1239's merge-manifest claim. `Stage::from_name`
is called by `crates/riptide-pack/examples/lookup.rs:27`, not by
`--merge-manifest`; those rows carry no stage name
(`crates/riptide-render/src/bin/native_pack.rs:63`), and the census parser uses
its own `stage_name` (`crates/riptide-pack/src/census.rs:226-232`, `:319-330`).
The review's name/order assertion and the rerun gates are in
[the review follow-up](2026-12-07-pack-stage-name-roundtrip-review.md).
