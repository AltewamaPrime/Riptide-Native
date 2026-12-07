command: cargo test --locked -p riptide-loader hle::xnetwork
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: E_NETWORK_UNREACHABLE is HRESULT_FROM_WIN32(ERROR_NETWORK_UNREACHABLE) 0x8007_04CF; the new pin failed against the old 0x8007_04D0 and passes after the change, with the 7 xnetwork tests, the 401-test loader suite, fmt, clippy, evidence, citation, anchor and payload checks clean
title: Use ERROR_NETWORK_UNREACHABLE (1231) in the offline XNetworking failure (#1244, claim #1346)

# Use ERROR_NETWORK_UNREACHABLE (1231) in the offline XNetworking failure (#1244, claim #1346)

`crates/riptide-loader/src/hle/xnetwork.rs:17-18` named `0x8007_04D0` as
`HRESULT_FROM_WIN32(ERROR_NETWORK_UNREACHABLE)`, but 1232 is
`ERROR_HOST_UNREACHABLE`. The Windows SDK header
`C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\shared\winerror.h`
defines the two values:

```text
line 7995: #define ERROR_NETWORK_UNREACHABLE        1231L
line 8004: #define ERROR_HOST_UNREACHABLE           1232L
```

`HRESULT_FROM_WIN32(1231)` is `0x8007_04CF`, and `HRESULT_FROM_WIN32(1232)` is
`0x8007_04D0`. The module docs and the reference say every offline query fails
with `ERROR_NETWORK_UNREACHABLE`, so the constant and its comment now carry
1231 / `0x8007_04CF`. Every call site already used the name; no provider slot,
vtable entry or loader ABI changed.

The change is the constant on `xnetwork.rs:18`, its comment on line 17, and one
new test pinning the value.

## Red first

The new test `the_network_unreachable_hresult_is_win32_1231` asserts
`E_NETWORK_UNREACHABLE == 0x8007_04CFu32 as i32`. Against the old constant it
failed:

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
running 7 tests
test hle::xnetwork::tests::online_network_levels_have_a_preferred_port ... ok
test hle::xnetwork::tests::the_port_result_uses_the_same_value_as_the_async_work ... ok
test hle::xnetwork::tests::the_connectivity_level_maps_the_knob ... ok
test hle::xnetwork::tests::the_offline_hint_says_no_connectivity_and_is_initialized ... ok
test hle::xnetwork::tests::the_ethernet_interface_knob_is_mapped ... ok
test hle::xnetwork::tests::the_network_unreachable_hresult_is_win32_1231 ... FAILED
test hle::xnetwork::tests::the_port_async_fails_offline_and_the_result_is_zero ... ok
thread 'hle::xnetwork::tests::the_network_unreachable_hresult_is_win32_1231' (39528) panicked at crates\riptide-loader\src\hle\xnetwork.rs:258:9:
assertion `left == right` failed
  left: -2147023664
 right: -2147023665
test result: FAILED. 6 passed; 1 failed; 0 ignored; 0 measured; 394 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-loader --lib`
```

This is the full test section of the red run.

The two decimal values are `0x800704D0` (the old host-unreachable value) and
`0x800704CF` (the expected network-unreachable value).

## Passing run

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
running 7 tests
test hle::xnetwork::tests::online_network_levels_have_a_preferred_port ... ok
test hle::xnetwork::tests::the_ethernet_interface_knob_is_mapped ... ok
test hle::xnetwork::tests::the_connectivity_level_maps_the_knob ... ok
test hle::xnetwork::tests::the_network_unreachable_hresult_is_win32_1231 ... ok
test hle::xnetwork::tests::the_offline_hint_says_no_connectivity_and_is_initialized ... ok
test hle::xnetwork::tests::the_port_result_uses_the_same_value_as_the_async_work ... ok
test hle::xnetwork::tests::the_port_async_fails_offline_and_the_result_is_zero ... ok
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 394 filtered out; finished in 0.00s
```

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 401 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.31s

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 360 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 427 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xnetwork.rs` (the constant, its comment, and
  the pinning test)
- `docs/evidence/2026-12-07/2026-12-07-xnetwork-network-unreachable.md` (this
  file)
- `docs/evidence/INDEX.md` (regenerated)

No game data and no GPU workload were used.
