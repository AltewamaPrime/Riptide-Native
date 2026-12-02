command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-dxil -p riptide-dxil-writer
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the reader now decodes InsertValue (27); the writer round-trip test that was red on master passes, along with the rest of riptide-dxil and riptide-dxil-writer.

## Before

`cargo +1.98.1 test --locked -p riptide-dxil-writer --test round_trip`

```text
test insertvalue_writes_relative_operands_and_literal_indices ... FAILED
thread ... panicked at crates/riptide-dxil-writer/tests/round_trip.rs:80:45:
reader parses the full module: UnknownInstruction(27)
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

## After

```text
Running unittests src/lib.rs (riptide-dxil)
test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/random.rs (riptide-dxil)
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running unittests src/lib.rs (riptide-dxil-writer)
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/round_trip.rs (riptide-dxil-writer)
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-dxil -p riptide-dxil-writer --all-targets -- -D warnings` clean.

## Scope

Reader support for `FUNC_CODE_INST_INSERTVAL = 27`: aggregate, value and the literal
index list. The result type is the aggregate type, matching LLVM's InsertValue. No
writer change and no title.
