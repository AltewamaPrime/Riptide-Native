command: cargo test --locked -p riptide-dxil
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; no title, no GPU
result: dxil tests pass, including the new symbol-table ID test; VST IDs 1<<32 and u64::MAX return `Error::CountTooLarge` before any resize/allocation.

# DXIL symbol-table ID bound (#587)

`symbol_names` now rejects a VST entry ID above `bitcode::MAX_COUNT` before converting it to `usize` or resizing the names vector. Valid forward references and duplicate names keep their existing behavior.
