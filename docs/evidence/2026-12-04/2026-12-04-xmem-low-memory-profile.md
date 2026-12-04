command: cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; windows-gnu target; no GPU; no title; no Wine
result: RIPTIDE_XMEM_PROFILE selects Default/LowMemory once and logs MEM-PROFILE; working-set statistics come from AddressSpace::usage() and the selected cap; transfer rounds to 2 MiB and refuses more than the used span. Tests cover both profiles and transfer; a live Windows run is still pending.
title: XMem LowMemory profile and statistics (#578)

# XMem LowMemory profile and statistics (#578)

`crates/riptide-loader/src/hle/xmem.rs`:

- `RIPTIDE_XMEM_PROFILE=low-memory` (case-insensitive, `low_memory` accepted) builds
  `AddressSpace::with_budget(MemoryBudget::low_memory())`; unset/`default` keeps the
  previous `default_profile()`. The choice is made once at `space()` init.
- `MEM-PROFILE` is logged once with the profile name, physical/alias caps, staging
  cap, directory cap and current physical in-use count.
- `XMemGetWorkingSetStatistics` now derives `title_limit`/`gpu_optimal_limit` from the
  physical cap (`min(cap, 12.5 GiB)` and `min(cap, 10 GiB)`), and the used fields from
  `AddressSpace::usage()`; Default keeps the old 12.5/10 GiB numbers, LowMemory gets
  the 7 GiB cap.
- `XMemTransferMemory(kind 0)` rounds the size up to 2 MiB and succeeds only when that
  rounded span is within the physical pages the title currently owns; kind != 0 and
  oversized transfers return 0. No pages are released by this accounting call.

```text
$ cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
    Checking riptide-loader v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.32s

$ cargo clippy --locked -p riptide-loader --lib --target x86_64-pc-windows-gnu -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.22s

$ cargo fmt --all -- --check
FMT_OK
```

New tests (Windows loader suite):

- `hle::xmem::tests::profile_names_select_default_or_low_memory`
- `hle::xmem::tests::profile_selection_and_stats_use_the_budget_caps`
- `hle::xmem::tests::a_transfer_rounds_to_two_mib_and_stays_within_the_used_span`
- the existing zero-size transfer test now takes the shared test lock.

The live `MEM-PROFILE` line and title acceptance under the 7 GiB cap are not observed
here (no title on WSL); that remains the Windows-run gate.
