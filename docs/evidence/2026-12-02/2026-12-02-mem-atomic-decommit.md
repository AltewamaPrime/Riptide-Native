command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-mem
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: decommit and release now reject a mapped page before freeing the committed prefix; two new multi-page tests fail on the old code and pass on the new code; the full mem suite is 48 tests.

## Before

`cargo +1.98.1 test -p riptide-mem --test page_table refuses_a_mapped_page_without`

```text
test decommit_refuses_a_mapped_page_without_touching_the_prefix ... FAILED
test release_refuses_a_mapped_page_without_touching_the_prefix ... FAILED
panicked at crates/riptide-mem/tests/page_table.rs:178:5:
assertion failed: matches!(space.query(A), PageState::Committed { .. })
test result: FAILED. 0 passed; 2 failed; 17 filtered out
```

The old loop freed the first committed page and only then hit the mapped second page.

## After

```text
test decommit_refuses_a_mapped_page_without_touching_the_prefix ... ok
test release_refuses_a_mapped_page_without_touching_the_prefix ... ok
test result: ok. 2 passed; 0 failed; 17 filtered out
```

Full crate:

```text
unittests:              3 passed
tests/budget.rs:        5 passed
tests/directory.rs:     8 passed
tests/page_table.rs:   19 passed
tests/physical_limit:   1 passed
tests/properties.rs:    1 passed
tests/replay.rs:        3 passed
tests/replay_windows:   4 passed
tests/ring_replay.rs:   3 passed
doc-tests:              1 passed
TOTAL: 48 passed, 0 failed
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-mem --all-targets -- -D warnings` clean.

## Scope

`AddressSpace::decommit`/`release` pre-scan mapped pages before mutating; the property model and two page-table tests match. Normal success paths are unchanged. No title, network or game data.
