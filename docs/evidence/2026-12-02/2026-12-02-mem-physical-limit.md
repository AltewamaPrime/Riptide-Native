command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-mem
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: allocate_physical(usize::MAX) now returns MemError::PhysicalPageLimit and leaves usage at zero; the full mem suite is 46 tests.

## Before

The budget is `physical_pages: u64::MAX` in the default profile, so only the budget was
checked. `Vec::with_capacity(usize::MAX)` panicked with `capacity overflow` before any
page-number check.

## After

```text
$ cargo +1.98.1 test --locked -p riptide-mem --test physical_limit
running 1 test
test physical_allocation_is_bounded_by_the_page_number_space ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`allocate_physical` preflights `free_frames + (MAX_PAGE_INDEX - next_frame >> 4)` before
reserving the output Vec. A request above that returns
`MemError::PhysicalPageLimit { requested, available }`; usage stays zero. The mid-loop
`PageNumber::from_frame` failure is unreachable after this preflight.

## Full crate

```text
unittests:              3 passed
tests/budget.rs:        5 passed
tests/directory.rs:     8 passed
tests/page_table.rs:   17 passed
tests/physical_limit:   1 passed
tests/properties.rs:    1 passed
tests/replay.rs:        3 passed
tests/replay_windows:   4 passed
tests/ring_replay.rs:   3 passed
doc-tests:              1 passed
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-mem --all-targets -- -D warnings` clean.

## Scope

One preflight and one named error variant. No page-table or budget algorithm change. No
title, network or game data.
