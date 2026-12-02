command: CARGO_HOME=$HOME/.cache/riptide-native/cargo cargo +stable test --locked -p riptide-dump
date: 2026-12-02
host: WSL Kali Linux; cargo 1.99.1 stable (repo pins 1.98.1); no title, no GPU
result: the new public-API test failed to compile before the re-export (E0432) and passes after; the full riptide-dump suite is 15 unit + 2 api + 1 doctest, with the real-capture test ignored.

## Before the re-export

`cargo +stable test --locked -p riptide-dump --test api`

```text
error[E0432]: unresolved import `riptide_dump::LineCounts`
 --> crates/riptide-dump/tests/api.rs:3:20
  |
3 | use riptide_dump::{LineCounts, PageDirectory};
  |                    ^^^^^^^^^^ no `LineCounts` in the root

error: could not compile `riptide-dump` (test "api") due to 1 previous error
```

## After the re-export

`cargo +stable test --locked -p riptide-dump`

```text
Running unittests src/lib.rs
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/api.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/real_dump.rs
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out

Doc-tests riptide_dump
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## Scope

`PageDirectory::counts()` already returned `pages::LineCounts`; the type was public
inside a private module but absent from the crate root. The re-export only makes the
existing return type nameable by external users. No parsing or behaviour change.
