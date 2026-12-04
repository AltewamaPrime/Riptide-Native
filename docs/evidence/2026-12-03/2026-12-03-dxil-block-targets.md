command: cargo test --locked -p riptide-dxil
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; synthetic bitcode records; no title, no GPU
result: dxil tests pass. A branch target and a phi incoming block target equal to block_count are rejected with `Error::BadRecord` during FunctionBody::parse; valid block targets keep decoding.

# DXIL block target bounds (#588)

`FunctionBody::parse` now checks `br`/`condbr`, `switch` default/case targets, and phi incoming block IDs against `block_count` before exposing the typed body. The lowerer therefore cannot index a nonexistent block from these malformed targets.
