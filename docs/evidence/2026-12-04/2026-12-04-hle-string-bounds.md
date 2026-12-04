command: cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; windows-gnu target; no GPU; no title; no Wine
result: The Windows-target build and clippy pass with the 4096-unit helper; the helper and the DStorage/LoadLibrary call-site tests compile, but the loader's HLE tests are cfg(windows) and run in Windows CI.
title: Bound HLE wide and narrow string walks (#591)

# Bound HLE wide and narrow string walks (#591)

A shared `hle::text` module provides `wide_text(ptr, max)` and `narrow_text(ptr, max)`:
both stop at `MAX_TEXT_UNITS = 4096` and return `None` when no NUL appears, and both
return `None` for a null pointer without reading. The local copies in `dstorage`,
`files`, `kernel` and `winhttp` are gone.

Callers now fail closed before forwarding a malformed string:

- `DStorage Factory.OpenFile` returns `E_INVALIDARG`.
- `LoadLibraryExW`, `LoadLibraryExA`, `GetModuleHandleW`, `GetModuleHandleA` and
  `GetProcAddress` return null.
- File APIs return null / `INVALID_FILE_ATTRIBUTES` (`u32::MAX`) / `0` as their
  signature allows.
- `WinHttpConnect` returns a null handle with `ERROR_INVALID_PARAMETER`.

```text
$ cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
    Checking riptide-loader v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 5.52s

$ cargo clippy --locked -p riptide-loader --lib --target x86_64-pc-windows-gnu -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.97s

$ cargo fmt --all -- --check
FMT_OK
```

The new tests are `hle::text::tests::{wide_reads_the_exact_nul_terminated_string,
wide_refuses_a_full_unterminated_buffer, narrow_reads_and_refuses_the_same_way}`,
`hle::dstorage::tests::open_file_refuses_an_unterminated_path`, and
`hle::kernel::tests::load_library_refuses_an_unterminated_wide_name`.

Local execution is not possible: `hle` is `#[cfg(windows)]`, and the cross test build
stops before our code with `dlltool 'x86_64-w64-mingw32-dlltool': No such file or
directory` (the WSL image has no MinGW binutils and no Wine). The Windows CI job runs
`cargo test --workspace`, which is the execution gate for these tests.
