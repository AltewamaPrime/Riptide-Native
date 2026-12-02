command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-bcpack
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the deterministic random-stream test passes; the riptide-bcpack suite is 9 decode + 1 random test; fmt and clippy are clean.

## Random streams

```text
running 1 test
test random_streams_never_panic ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The synthetic table fixture is parsed once, then each BC format (1, 3-7) gets 256 random
streams of 0..4096 bytes and a random block count up to 15. `decode` only has to return;
a panic fails the test.

## Full crate

```text
Running tests/decode.rs
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/random.rs
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-bcpack --all-targets -- -D warnings` clean.

## Scope

One deterministic test. No decoder or API change. No game data and no network.
