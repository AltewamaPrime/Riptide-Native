command: cargo test --locked -p riptide-render roots
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; NVIDIA GeForce RTX 5080 and AMD Radeon(TM) Graphics; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: The two new roots tests reach RootMapError::Duplicate and RootMapError::DwordOutOfRange; each fails when its production check is mutated and reverts cleanly; the crate suite, fmt, clippy and repository gates pass
title: Cover the duplicate and dword-range user-data errors (#1238, claim #1403)

# Cover the duplicate and dword-range user-data errors (#1238, claim #1403)

`map_user_data` (`crates/riptide-render/src/roots.rs:163-242`) is the only
authority for the translated shader's `b0` dwords. Two of its error arms had no
test: the duplicate declaration check (`crates/riptide-render/src/roots.rs:178-180`)
and the constants dword bounds check
(`crates/riptide-render/src/roots.rs:205-215`). Only the other five arms were
exercised.

## Change

Test only, in `crates/riptide-render/src/roots.rs:304-329`. No production change
was needed.

- `a_duplicate_user_data_dword_fails_by_name` declares `b0[4]` twice from a
  table at root 0. The first declaration maps, the second reaches `seen[4]` and
  must return `RootMapError::Duplicate { index: 4 }`.
- `a_constants_dword_past_the_binding_fails_with_its_length` declares a
  constants binding of one dword (`vec![7]`) and reads dword 2. The lookup
  misses, and the test pins
  `RootMapError::DwordOutOfRange { index: 0, slot: 1, dword: 2, len: 1 }`.

## Red: the acceptance mutations

The tests cover existing behavior, so their first run passed. The red proof is
the issue's mutation for each arm. Each mutation was applied alone, run with
the `roots` filter, and reverted before the next one.

Mutation 1 removed the duplicate check at
`crates/riptide-render/src/roots.rs:178-180`. The duplicate test then failed
because the second declaration was accepted:

```powershell
cargo test --locked -p riptide-render roots
```

```text
running 9 tests
test roots::tests::a_duplicate_user_data_dword_fails_by_name ... FAILED
test roots::tests::a_constants_dword_past_the_binding_fails_with_its_length ... ok

thread 'roots::tests::a_duplicate_user_data_dword_fails_by_name' (40456) panicked at crates\riptide-render\src\roots.rs:307:86:
called `Result::unwrap_err()` on an `Ok` value: [0, 0, 0, 0, 96, 0, 0, 0]

test result: FAILED. 8 passed; 1 failed; 0 ignored; 0 measured; 28 filtered out; finished in 0.00s
```

Mutation 2 replaced the bounds lookup
`values.get(user.dword as usize)` (`crates/riptide-render/src/roots.rs:208`)
with a clamp to the last bound dword. The short binding then silently returned
`7` instead of failing, and only the new dword test failed:

```powershell
cargo test --locked -p riptide-render roots
```

```text
running 9 tests
test roots::tests::a_duplicate_user_data_dword_fails_by_name ... ok
test roots::tests::a_constants_dword_past_the_binding_fails_with_its_length ... FAILED

thread 'roots::tests::a_constants_dword_past_the_binding_fails_with_its_length' (42468) panicked at crates\riptide-render\src\roots.rs:318:88:
called `Result::unwrap_err()` on an `Ok` value: [7, 0, 0, 0]

test result: FAILED. 8 passed; 1 failed; 0 ignored; 0 measured; 28 filtered out; finished in 0.00s
```

Both mutations were reverted. The production diff contains only the two test
additions; the commit also adds this evidence file and its index entry.

## Green

With the production code restored, the focused filter passes:

```powershell
cargo test --locked -p riptide-render roots
```

```text
running 9 tests
test roots::tests::a_constants_dword_past_the_binding_fails_with_its_length ... ok
test roots::tests::a_duplicate_user_data_dword_fails_by_name ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 28 filtered out; finished in 0.00s
```

## Full crate suite

`cargo test --locked -p riptide-render` exits 0. These are all of its
`test result:` lines.

```powershell
cargo test --locked -p riptide-render
```

```text
test result: ok. 36 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.04s
test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.20s
test result: ok. 1 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 1 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## Formatting and lints

```powershell
cargo fmt --all -- --check
cargo clippy --locked -p riptide-render --all-targets -- -D warnings
```

```text
FMT_EXIT=0
CLIPPY_EXIT=0
```

## Repository checks

```powershell
python tools/citation-check.py
python tools/anchor-check.py
python tools/payload-guard.py crates/riptide-render/src/roots.rs docs/evidence/2026-12-07/2026-12-07-roots-user-data-errors.md
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
```

```text
citation-check: checked 447 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 50 anchor link(s) in 448 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
payload-guard: checked 2 path(s); 0 problem(s)
docs/evidence/INDEX.md is up to date
checked 380 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale
```

The payload guard was also run after the commit as
`python tools/payload-guard.py --diff-from upstream/master`; its output is in
the pull request.

## Review correction

The independent review found that mutation 2's panic location had been copied
from the pre-rustfmt test (`319:80`). The mutation was rerun on the final test
and the current location is `318:88`, quoted above. The review also noted that
`contains("has only 1 dwords")` pinned the production message's grammar; the
test now asserts the grammar-independent `contains("has only 1")`, while the
structured `len: 1` assertion still pins the length.
