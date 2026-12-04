command: cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; windows-gnu target; no GPU; no title; no Wine
result: The Windows-target build and clippy pass with a PHYSICAL_OPS guard spanning the XMem model free and backing removal; an allocate now waits for that window, and the regression test is added.
title: Atomic XMem model free and backing removal (#520)

# Atomic XMem model free and backing removal (#520)

`xmem_free_physical_pages` freed the model under the `SPACE` lock, dropped it, and
removed the backing entries later under the `PHYSICAL` lock. A concurrent
`xmem_allocate_physical_pages` could take the same frame in that window, insert its new
section, and then have the free remove it.

A `PHYSICAL_OPS` mutex now spans both steps in allocate and free. No other path takes
that mutex, so the existing `SPACE`/`PHYSICAL` lock order is unchanged and there is no
new lock cycle.

```text
$ cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
    Checking riptide-loader v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.51s

$ cargo clippy --locked -p riptide-loader --lib --target x86_64-pc-windows-gnu -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.70s

$ cargo fmt --all -- --check
FMT_OK
```

Regression test: `hle::xmem::tests::an_allocate_waits_for_an_in_flight_free`. It holds the
same guard the free path holds across its two steps, starts an allocate on another
thread, asserts it does not report within 50 ms (the old split-lock path has no such
shared window and would complete immediately), drops the guard, and asserts the
allocation completes and can be freed.

Local execution is not possible: `hle` is `#[cfg(windows)]`, and the cross test build
stops on the missing `x86_64-w64-mingw32-dlltool` (no MinGW binutils/Wine in WSL). The
Windows CI job runs `cargo test --workspace`, which is the execution gate.
