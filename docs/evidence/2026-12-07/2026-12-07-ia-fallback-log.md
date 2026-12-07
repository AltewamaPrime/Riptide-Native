command: cargo test --locked -p riptide-loader d3d12
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: a committed-fallback address logs one IA-FALLBACK resolved line and no E_INVALIDARG, a genuine two-stage failure logs the real E_INVALIDARG even after the resolved log fills, each outcome log is capped at 256 addresses, and 165 d3d12 tests, 385 riptide-loader tests, fmt and clippy pass
title: IA committed fallback logs one outcome per address and outcome (#1280, claim #1284)

# IA committed fallback logs one outcome per address and outcome (#1280, claim #1284)

`host_buffer_address` treats a title-pool address as a first-stage miss by
design; the caller then tries `upload_committed_ia`, which creates or reuses
the committed host buffer. The miss printed
`... has no registered resource -> E_INVALIDARG` on every bind, so a resolved
address looked like a hard rejection. Issue #1280 measured 3,218 such lines
against 10 `IA-COMMITTED` creates in Run 565. This change is logging only: the
two stages run in the same order, and no ABI, offset or vtable slot changed.

## Change

- `host_buffer_address` no longer prints `E_INVALIDARG` when its caller will
  try the committed fallback. `host_buffer_miss_message` is the gate: it
  returns `None` for a fallback caller and the real rejection line for the
  one-stage root-view caller (`set_graphics_root_view`), which still returns
  `E_INVALIDARG` on a miss.
- `resolve_ia_buffer_address` is a thin wrapper over `resolve_ia_buffer_with`,
  which takes the committed stage as a closure and returns the outcome line.
  Tests drive that production resolver with a synthetic committed stage; the
  production wrapper drops the returned line after printing it.
- Resolved and failed outcomes have separate once-per-address gates, each a
  `Vec<u64>` capped at 256 addresses (`IA_FALLBACK_LOG_CAP`). A full resolved
  log therefore cannot suppress a later genuine failure. Neither list can grow
  for the process lifetime. A later failure for an address already logged as
  resolved is a correction and logs the real `E_INVALIDARG`.
- `IA-COMMITTED` remains the creation trace, so its `total=` counter still
  names buffer reuse. It is not emitted per call.
- Disclosure: a terminal IA failure is now noted to the failure census as
  `<label> fallback` instead of `<label> first-stage`; the `query_backing`-miss
  branch, which previously emitted no note, now records one too. Per-call
  counting is unchanged; only the census key and that added branch note differ.

## TDD

The logging test first ran against a stub that reproduced the old behaviour
(always return the `E_INVALIDARG` text, no once gate, no cap):

```text
thread 'hle::d3d12_xs::tests::a_resolved_committed_fallback_logs_one_line_without_e_invalidarg' panicked at crates\riptide-loader\src\hle\d3d12_xs.rs:26041:9:
assertion failed: first.starts_with("IA-FALLBACK IASetVertexBuffers")
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 381 filtered out
```

A review found that one shared gate could fill with resolved addresses and
suppress a later failure. The starvation test first ran with both outcomes
sharing the resolved gate:

```text
thread 'hle::d3d12_xs::tests::a_failure_is_logged_after_the_resolved_log_fills' panicked at crates\riptide-loader\src\hle\d3d12_xs.rs:26196:14:
a failure is not starved by the resolved cap
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 382 filtered out
```

After the separate gates and the production-path tests:

```text
test hle::d3d12_xs::tests::a_failed_committed_fallback_logs_the_real_error_once ... ok
test hle::d3d12_xs::tests::a_fallback_miss_does_not_log_the_first_stage_rejection ... ok
test hle::d3d12_xs::tests::a_failure_is_logged_after_the_resolved_log_fills ... ok
test hle::d3d12_xs::tests::a_resolved_address_that_later_fails_logs_the_real_error ... ok
test hle::d3d12_xs::tests::a_resolved_committed_fallback_logs_one_line_without_e_invalidarg ... ok
test hle::d3d12_xs::tests::the_fallback_logs_are_bounded ... ok
test result: ok. 165 passed; 0 failed; 0 ignored; 0 measured; 220 filtered out; finished in 0.19s
```

The miss test calls `host_buffer_miss_message` with the fallback flag and
asserts it returns `None`, then with the one-stage flag and asserts the exact
`... -> E_INVALIDARG` line. The resolved test calls
`resolve_ia_buffer_with`, asserts the returned `IA-FALLBACK
IASetVertexBuffers` line contains `resolved=committed` and does not contain
`E_INVALIDARG`, and asserts the second lookup of the same address returns no
line. The failure test does the same for `failed=host+committed` and a real
`E_INVALIDARG`. The transition test resolves an address, then makes the same
address fail and asserts the real `E_INVALIDARG` still logs. The starvation
test fills the resolved gate with 256 addresses, confirms the 257th resolved
address is silent, then confirms a failed address still returns the
`E_INVALIDARG` line. The bounded test fills both gates to 256, refuses the
257th in each, and asserts both list lengths.

## Offline checks

Full `riptide-loader` suite:

```text
running 385 tests
test result: ok. 385 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
```

Formatting:

```text
$ cargo fmt --all -- --check
fmt_exit=0
```

Clippy:

```text
$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 3.63s
```

## Live-run acceptance

**UNVERIFIED.** No title instance was launched: this machine follows the
single-instance policy and this slice has no title launch. The unit proof is
the evidence for the logging behaviour; a real content run over the same
content (at most one `IA-FALLBACK` line per distinct address and outcome, and
no `E_INVALIDARG` for an address the committed path resolves) is still
required before #1280 closes.

## Scope

Changed: `crates/riptide-loader/src/hle/d3d12_xs.rs` (the fallback logging, its
six tests, and the root-view call's explicit one-stage flag) and this entry
plus the generated `docs/evidence/INDEX.md`. No resolution-order, ABI,
offset, vtable-slot, game-data, `tools/` or `native_pack` change.
