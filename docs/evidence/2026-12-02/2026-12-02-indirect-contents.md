command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-render --test indirect_exec
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the strict CPU-contents path passes 12/12 indirect_exec tests; the normal path clamps count above max, the strict path names CountAboveMax, CountValueMismatch and CountValueWithoutBuffer, and decoded records match the CPU bytes for all four kinds.

## Indirect exec suite

```text
running 12 tests
test dispatch_and_mesh_keep_their_signature ... ok
test draw_indexed_reads_the_count_buffer ... ok
test draw_uses_max_count_when_there_is_no_count_buffer ... ok
test normal_path_clamps_count_above_max ... ok
test strict_contents_reject_a_cpu_count_that_disagrees_with_the_buffer ... ok
test strict_contents_reject_count_above_max_without_a_host_call ... ok
test strict_contents_return_the_decoded_records ... ok
test strict_rejects_a_cpu_count_without_a_count_buffer ... ok
test strict_without_a_count_buffer_uses_max_count ... ok
test random_small_inputs_do_not_panic ... ok
test validation_errors_make_no_host_call ... ok
test zero_count_is_a_valid_host_call ... ok
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The strict test decodes Draw, DrawIndexed, Dispatch and DispatchMesh from explicit CPU
bytes and checks every field. The normal path with a count buffer of 5 and max 2 still
calls the host with the clamped count 2. The strict path names 5 > 2 and records no host
call; it also names a CPU count that disagrees with the count buffer, and it rejects a
CPU count supplied without a count buffer. With no count buffer and no CPU count it uses
max_count and the host call carries no count.

## Full render crate

```text
Running unittests src/lib.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/barrier.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/indirect_exec.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/pso.rs
test result: ok. 12 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-render --all-targets -- -D warnings` clean.

## Scope

`riptide-render::indirect_exec` plus its tests. No submit, no recording, no
`d3d12_xs.rs` wiring, no device. The normal path is unchanged except that a count above
max now clamps to max, matching D3D12 and the maintainer's note in #103.
