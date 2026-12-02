command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-render --test indirect_exec
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the new indirect_exec tests pass (6/6) and the full riptide-render suite is 12 unit + 10 barrier + 6 indirect_exec + 10 pso; fmt and clippy are clean.

## Indirect execution

```text
running 6 tests
test dispatch_and_mesh_keep_their_signature ... ok
test draw_indexed_reads_the_count_buffer ... ok
test draw_uses_max_count_when_there_is_no_count_buffer ... ok
test random_small_inputs_do_not_panic ... ok
test validation_errors_make_no_host_call ... ok
test zero_count_is_a_valid_host_call ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The fake host captures the signature, max count, decoded count, argument offset/bytes,
count-buffer offset/bytes. The four argument kinds are covered; the count-buffer and
max-count paths are both exercised. Every validation error creates no call.

## Full render crate

```text
Running unittests src/lib.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/barrier.rs
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/indirect_exec.rs
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/pso.rs
test result: ok. 10 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-render --all-targets -- -D warnings` clean.

## Scope

New `riptide-render::indirect_exec` module and tests only. No submit, no recording, no
`d3d12_xs.rs` wiring, no device. The argument records are decoded for validation only;
the fake host proves the exact call.
