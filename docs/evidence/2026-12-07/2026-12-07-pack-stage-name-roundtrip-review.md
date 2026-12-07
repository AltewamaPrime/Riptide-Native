command: cargo test --locked -p riptide-pack
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; NVIDIA GeForce RTX 5080 and AMD Radeon(TM) Graphics; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: The review's self-reference and rationale findings are fixed; the test now pins all eight names in wire order, a name typo fails it, the evidence names the real from_name caller, and the crate suite, fmt, clippy and repository checks pass
title: Strengthen the pack stage round-trip test after review (#1239, claim #1360)

# Strengthen the pack stage round-trip test after review (#1239, claim #1360)

PR #1362 merged as `70689f9` while its independent review was still running.
The review found that the new test could not catch the `name()` typo it was
meant to guard, and that the evidence repeated the issue's claim about
`--merge-manifest` even though that path does not use `Stage::from_name`. This
follow-up fixes both in the same test and records the corrected rationale.

## Review findings

1. **The round-trip was self-referential.** The loop parsed
   `Stage::from_name(stage.name())` and compared it with the same `stage`;
   because `from_name` searches by `name()`, a typo such as `"VS"` becoming
   `"VX"` still round-trips. A stage missing from `ALL` was never visited.
2. **The evidence named the wrong caller.** `Stage::from_name` is called by
   `crates/riptide-pack/examples/lookup.rs:27`, not by the merge-manifest path.
   `--merge-manifest` rows are `<container> <node_mask> <flags>
   [<expected-key>]` (`crates/riptide-render/src/bin/native_pack.rs:63`), and
   the census parser uses its own `stage_name`
   (`crates/riptide-pack/src/census.rs:226-232`, `:319-330`).
3. **Minor:** the two committed-check outputs were pasted in a different order
   than their commands.

## Change

Test only. The test pins the public name set and wire order before the existing
loop, at `crates/riptide-pack/src/lib.rs:676-680`:

```rust
assert_eq!(
    Stage::ALL.map(Stage::name),
    ["VS", "PS", "CS", "GS", "HS", "DS", "MS", "AS"],
    "Stage::ALL must name every stage in wire order"
);
```

That catches a name typo, a missing or duplicate `ALL` entry, and an order
change. The loop below it still covers the exact, mixed-case, lowercase and
unknown/empty behavior. No production change was needed.

## Red: the review's name-typo mutation

The new assertion was checked against the failure the review described.
Temporarily changing `Self::Vs => "VS"` to `Self::Vs => "VX"` made the test
fail at the new assertion, exit 101:

```powershell
cargo test --locked -p riptide-pack stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty -- --nocapture
```

```text
thread 'tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty' (41856) panicked at crates\riptide-pack\src\lib.rs:676:9:
assertion `left == right` failed: Stage::ALL must name every stage in wire order
  left: ["VX", "PS", "CS", "GS", "HS", "DS", "MS", "AS"]
 right: ["VS", "PS", "CS", "GS", "HS", "DS", "MS", "AS"]
test tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty ... FAILED

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
```

Reverted; `name()` is byte-identical to `upstream/master`.

## Red: the original case-insensitivity mutation

Dropping `eq_ignore_ascii_case` for exact equality still fails on the mixed-case
assertion, now at `crates/riptide-pack/src/lib.rs:690`, exit 101:

```text
thread 'tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty' (41192) panicked at crates\riptide-pack\src\lib.rs:690:13:
assertion `left == right` failed: Vs must parse to Vs
  left: None
 right: Some(Vs)
test tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty ... FAILED

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
```

Reverted; `from_name` is byte-identical to `upstream/master`.

## Green

```powershell
cargo test --locked -p riptide-pack stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty
```

```text
running 1 test
test tests::stage_names_round_trip_case_insensitively_and_reject_unknown_or_empty ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.00s
```

## Full crate suite

```powershell
cargo test --locked -p riptide-pack
```

```text
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.12s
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

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
python tools/citation-check.py
python tools/anchor-check.py
```

```text
wrote docs/evidence/INDEX.md (367 entries; 0 missing dates)
docs/evidence/INDEX.md is up to date
checked 367 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 50 anchor link(s) in 435 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
```

After the commit, the changed-entry and payload gates read the committed diff:

```powershell
python tools/payload-guard.py --diff-from upstream/master
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
payload-guard: checked 4 path(s); 0 problem(s)
checked 2 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
```

## Review record

The independent reviewer checked `94f74d9..532d1cf` and returned "With fixes":
no critical issues, two important findings (the self-reference and the wrong
caller), one minor output-order finding, and no declined behaviors that affect
this test. The self-reference fix is the new assertion above; the rationale
correction is this file plus the pointer appended to the original evidence.
