command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-dxbc
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the deterministic random-input test passes; the riptide-dxbc suite is 7 container + 1 random + 2 shader_census tests; fmt and clippy are clean.

## Random input

```text
running 1 test
test random_bytes_with_the_magic_do_not_panic ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

1024 buffers of 32..256 bytes. Half start with the `DXBC` magic and a quarter also carry
a self-consistent size field, so the parser reaches past the first magic check. The test
only requires `Container::parse` to return; a panic fails it.

## Full crate

```text
Running tests/container.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/random.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/shader_census.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-dxbc --all-targets -- -D warnings` clean.

## Scope

One deterministic test. No parser, API or CLI change. No game data and no network.
