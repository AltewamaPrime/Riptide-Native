command: PowerShell: $env:CARGO_INCREMENTAL="0"; cargo test --locked -p riptide-loader --lib hle::page_pool
date: 2026-12-03
host: Windows host via WSL; cargo 1.98.1; no title, no GPU
result: duplicate and overlapping live page pools return RegisterError::Overlap before mutating the table; adjacent ranges still register; unregister/re-register works; all four page-pool tests pass.

# Page-pool duplicate/overlap semantics (#343)

`PagePool::register` now checks every live pool before pushing:

```rust
if pools.iter().flatten().any(|pool| base < pool.end() && pool.base < end) {
    return Err(RegisterError::Overlap);
}
```

A duplicate exact range and a partial overlap both fail atomically. An adjacent
non-overlapping range is accepted. `unregister` clears only the named handle; a resource
already created in that pool keeps its host range. A new placement in that range after
unregister has no live pool and is a named failure in the existing placement path.

```text
cargo test --locked -p riptide-loader --lib hle::page_pool
running 4 tests
test hle::page_pool::tests::registers_the_32_bit_range_and_rejects_bad_ranges ... ok
test hle::page_pool::tests::registers_a_40_bit_pool_with_the_translator_fields ... ok
test hle::page_pool::tests::an_unregistered_handle_cannot_be_reused ... ok
test hle::page_pool::tests::duplicate_and_overlapping_live_pools_are_rejected_atomically ... ok
test result: ok. 4 passed; 0 failed; 0 ignored
```

The existing test's 33-bit pool was moved to a non-overlapping 46-bit range so the
parallel test set does not alias the 40-bit test pool. No `d3d12_xs.rs` change.
