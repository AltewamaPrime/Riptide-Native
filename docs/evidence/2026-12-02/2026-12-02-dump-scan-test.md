command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-dump
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the new Dump::scan test passes; the full riptide-dump suite is 15 unit + 4 api + 1 scan + 1 doctest, with the real-capture test ignored.

## Scan test

`cargo +1.98.1 test --locked -p riptide-dump --test scan`

```text
running 1 test
test scan_finds_one_aligned_header_and_counts_every_window ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The temporary capture has an empty `pages.txt` and a 0x200-byte arena with one
valid header at offset 0x40. `Dump::scan` must report 8 aligned windows and exactly
one `ScanEntry` at arena 0, offset 0x40, version 6, one element. A scan that skipped
aligned windows or misreported the arena/offset would fail the assertions.

## Full crate

`cargo +1.98.1 test --locked -p riptide-dump`

```text
Running unittests src/lib.rs
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/api.rs
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/real_dump.rs
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out

Running tests/scan.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Doc-tests riptide_dump
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```
