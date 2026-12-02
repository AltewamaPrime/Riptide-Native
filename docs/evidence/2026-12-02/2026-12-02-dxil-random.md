command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-dxil
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the deterministic random-input test passes; the riptide-dxil suite is 6 unit + 1 random test; fmt and clippy are clean.

## Random input

```text
running 1 test
test random_bitcode_with_the_magic_never_panics ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

1024 buffers of 16..272 bytes, all starting with the LLVM bitcode magic. The test only
requires `parse` to return; a panic fails it.

## Full crate

```text
Running unittests src/lib.rs
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/random.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-dxil --all-targets -- -D warnings` clean.

## Scope

One deterministic test. No parser or API change. No game data and no network.
