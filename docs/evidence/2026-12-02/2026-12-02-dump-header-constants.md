command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-dump
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the new api tests failed to compile before the re-exports (E0432) and pass after; the full riptide-dump suite is 15 unit + 4 api + 1 doctest, with the real-capture test ignored.

## Before the re-export

`cargo +1.98.1 test --locked -p riptide-dump --test api`

```text
error[E0432]: unresolved imports `riptide_dump::MARK_BOTTOM_LEVEL`,
`riptide_dump::MARK_COMPACTED`, `riptide_dump::MARK_PACKED`,
`riptide_dump::MARK_REHYDRATED`, `riptide_dump::NODE_BYTES`, `riptide_dump::PAGE`
 --> crates/riptide-dump/tests/api.rs:4:17
  |
4 |     LineCounts, MARK_BOTTOM_LEVEL, MARK_COMPACTED, MARK_PACKED, MARK_REHYDRATED, NODE_BYTES,
  |                 ^^^^^^^^^^^^^^^^^  ^^^^^^^^^^^^^^  ^^^^^^^^^^^  ^^^^^^^^^^^^^^^  ^^^^^^^^^^ no `NODE_BYTES` in the root
```

## After the re-export

`cargo +1.98.1 test --locked -p riptide-dump`

```text
Running unittests src/lib.rs
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/api.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/real_dump.rs
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out

Doc-tests riptide_dump
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## Scope

`header.rs` already declared `NODE_BYTES` and the four `MARK_*` masks, and `pages.rs`
declared `PAGE`, all as documented `pub` items, but the private modules made them
unreachable from outside the crate. The re-exports only expose the existing items;
parsing and values are unchanged. The tests pin the public paths and the values
(`64`, `0x8000`, `0x0004`, `0x0002`, `0x0100`, `64 * 1024`).
