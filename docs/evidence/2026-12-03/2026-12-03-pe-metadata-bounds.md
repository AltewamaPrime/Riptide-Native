command: cargo test --locked -p riptide-pe && cargo check --locked --workspace
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; synthetic PE fixtures; no title, no GPU
result: riptide-pe 20 unit + 8 pdata tests pass, 1 title test ignored; `cargo check --workspace` passes. New tests cover FirstThunk=0 rejection, section-mapping precedence for `.pdata`, and an export RVA equal to SizeOfImage. The Windows-only loader check could not be cross-compiled because the x86_64-pc-windows-gnu target is not installed in this checkout.

# PE metadata bounds (#398/#399/#400)

- `entries()` rejects an import address table at RVA 0 before it can become a loader write target. `win.rs` also refuses a zero or out-of-image slot before `VirtualProtect`.
- `.pdata` now prefers a section mapping whenever the RVA is covered by a section; the file-offset-equals-RVA header path is only used for RVAs outside every section.
- `parse_exports` receives `SizeOfImage` and rejects an address-table entry outside it instead of exposing a wrapped RVA.

```text
cargo test --locked -p riptide-pe
20 passed; 0 failed
8 passed; 0 failed
1 ignored (requires RIPTIDE_TITLE_EXE)

cargo check --locked --workspace
Finished `dev` profile
```
