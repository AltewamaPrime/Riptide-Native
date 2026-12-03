command: cargo +1.98.1 test --locked -p riptide-dxil --lib rejects_an_oversized_block_count_without_allocating
date: 2026-12-03
host: WSL Kali Linux; cargo 1.98.1 pinned; no GPU, no title, no game data
result: an oversized FUNC_DECLAREBLOCKS count now returns CountTooLarge before allocating the BasicBlock vector; the valid function-body tests still pass.

# Bounded FUNC_DECLAREBLOCKS allocation (#333)

## Before

`crates/riptide-dxil/src/function.rs` read the count from the
`FUNC_DECLAREBLOCKS` record and immediately did:

```rust
let count = cursor.next()? as u32;
body.block_count = count;
body.blocks = vec![BasicBlock::default(); count as usize];
```

A synthetic function body with value `u32::MAX` requested about four billion
`BasicBlock`s before any other check. The bitstream reader's `MAX_COUNT` cap is not
used in this path.

## After

The count is converted to `usize`, rejected if it exceeds the containing block's
record count, then converted to `u32`. The error is `Error::CountTooLarge(requested)`;
no vector is allocated for the malformed case.

```text
cargo +1.98.1 test --locked -p riptide-dxil --lib rejects_an_oversized_block_count_without_allocating
test function::tests::rejects_an_oversized_block_count_without_allocating ... ok
test result: ok. 1 passed; 0 failed; 0 ignored
```

Full `riptide-dxil` tests and clippy are green; the existing valid function-body
fixtures are unchanged.

## Scope

`riptide-dxil` parser bound plus one unit test. No reader format, lowering, writer,
loader, GPU or game-data change.
