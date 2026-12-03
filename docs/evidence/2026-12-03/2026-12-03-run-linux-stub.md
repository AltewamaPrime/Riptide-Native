command: cargo clippy --locked --workspace --all-targets -- -D warnings && cargo run --locked -p riptide-loader --example run
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; no title, no GPU
result: workspace all-targets clippy passes with `-D warnings`; the Linux example prints `Windows only` and exits 0. The real runner body is under `#[cfg(windows)]` and was not cross-compiled because the Windows GNU target is not installed.

# Windows-only runner example on Linux (#389)

The runner implementation is now inside a `#[cfg(windows)] mod windows_impl`, with a non-Windows `main` that prints `Windows only`. This keeps the example in `cargo --all-targets` on both platforms without compiling Windows APIs on Linux.

```text
cargo clippy --locked --workspace --all-targets -- -D warnings
Finished

cargo run --locked -p riptide-loader --example run
Windows only
exit=0
```
