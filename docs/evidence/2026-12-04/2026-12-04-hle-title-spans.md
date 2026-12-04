command: cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; windows-gnu target; no GPU; no title; no Wine
result: The Windows-target build and clippy pass with title_span guards; overflow and unreadable-span tests are added for XMem free/copy and the active root-constant/rect slices, which Windows CI executes.
title: Checked title array spans before HLE slicing (#589)

# Checked title array spans before HLE slicing (#589)

`title_pointer` now backs a shared `title_span(address, count, unit)`: it checks
`count * unit` for overflow and then the whole span is a readable committed region
inside the user range. A malformed array is refused before any `from_raw_parts`.

Applied to:

- `xmem_free_physical_pages` (`n` page numbers), `map_pages` (`n` page numbers) and
  `copy_page_mappings` (batch array plus each batch's range array).
- `SetComputeRoot32BitConstants` (`count` dwords). This is the active root-constant
  slice; graphics constants remain `E_NOTIMPL`.
- `ClearRenderTargetView` (`count` rects).
- `ExecuteCommandLists` (`count` list pointers).

Unchecked address arithmetic in the same XMem paths now uses `checked_mul`/`checked_add`
for frame offsets, pool ranges, destination advances and the per-view address. A failed
check returns the caller's failure shape (`0`, null, `E_INVALIDARG`) with a named line.

```text
$ cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
    Checking riptide-loader v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.59s

$ cargo clippy --locked -p riptide-loader --lib --target x86_64-pc-windows-gnu -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.76s
```

New tests:

- `xmem::tests::a_free_count_that_overflows_the_span_is_refused`
- `xmem::tests::a_free_pointer_outside_the_readable_range_is_refused`
- `xmem::tests::a_copy_batch_count_that_cannot_be_read_is_refused`
- `d3d12_xs::tests::compute_constants_refuse_an_overflowing_span_before_the_host`
- `d3d12_xs::tests::a_clear_with_an_overflowing_rect_count_is_refused`

`hle` is `#[cfg(windows)]`; WSL has no MinGW binutils/Wine for the cross test binary, so
the Windows CI job runs `cargo test --workspace` as the execution gate. No title call
above the cap was measured here; the guard is the user-range/committed-region bound.
