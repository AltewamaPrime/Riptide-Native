command: cargo test --locked -p riptide-loader hle::xnetwork
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: slot 8 begins with S_OK and XAsyncGetStatus reports E_NETWORK_UNREACHABLE; a null block is E_INVALIDARG; the new red-first test failed against the synchronous net_fail, the binding pin failed against the old slot-8 binding, and both pass after the change, with the 9 xnetwork tests, the 403-test loader suite, fmt, clippy, evidence, citation, anchor and payload checks clean
title: Serve XNetworking slot 8 as an async call (#1242, claim #1368)

# Serve XNetworking slot 8 as an async call (#1242, claim #1368)

`XNetworking` slot 8, `QuerySecurityInformationForUrlAsync`, was bound to the
synchronous `net_fail`, so a title calling it got
`E_NETWORK_UNREACHABLE` from begin and never had an async block to poll. The
offline answer is still a failure, but the call shape must be asynchronous:
begin returns `S_OK`, and `XAsyncGetStatus` reports the failure.

`crates/riptide-loader/src/hle/xnetwork.rs:149-165` now begins with
`xasync::finished(block, identity, E_NETWORK_UNREACHABLE)` and returns its
result, which is `S_OK` for a valid block. A null block reaches
`XAsyncBegin`, which returns `E_INVALIDARG`. The result identity is the
module-local `SECURITY_ID` at `crates/riptide-loader/src/hle/xnetwork.rs:145-147`;
the shared `xasync::finished` signature is
`pub fn finished(block: *mut AsyncBlock, identity: *const c_void, hr: HRESULT) -> HRESULT`,
and no shared `SECURITY_ID` exists, so this module defines the identity symbol
as the other providers do. A failed call never fetches the result, so the
identity is only a stable token.

The vtable binding is at `crates/riptide-loader/src/hle/xnetwork.rs:259`.
Slots 9-14 still bind `net_fail` (`crates/riptide-loader/src/hle/xnetwork.rs:260-265`)
and slot 15 is still the connectivity hint
(`crates/riptide-loader/src/hle/xnetwork.rs:167-192`). The binding itself is
pinned by
`hle::xnetwork::tests::the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged`
(`crates/riptide-loader/src/hle/xnetwork.rs:379-386`).

## Red first

The new test
`hle::xnetwork::tests::the_security_query_async_begins_then_reports_unreachable`
was added before the binding (`crates/riptide-loader/src/hle/xnetwork.rs:360-377`).
Against the unchanged module it did not compile, because the async wrapper did
not exist:

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
error[E0425]: cannot find function `net_security_async` in this scope
   --> crates\riptide-loader\src\hle\xnetwork.rs:343:13
    |
343 |             net_security_async(std::ptr::null(), url, &mut block),
    |             ^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `net_security_async` in this scope
   --> crates\riptide-loader\src\hle\xnetwork.rs:352:13
    |
352 |             net_security_async(std::ptr::null(), url, std::ptr::null_mut()),
    |             ^^^^^^^^^^^^^^^^^^ not found in this scope

For more information about this error, try `rustc --explain E0425`.
error: could not compile `riptide-loader` (lib test) due to 2 previous errors
```

To watch the behaviour fail against `net_fail` rather than only the missing
name, the slot was first given a wrapper that delegated to the synchronous
`net_fail`. The begin assertion then failed with the synchronous failure value:

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
running 8 tests
test hle::xnetwork::tests::the_security_query_async_begins_then_reports_unreachable ... FAILED
test result: FAILED. 7 passed; 1 failed; 0 ignored; 0 measured; 394 filtered out; finished in 0.00s

---- hle::xnetwork::tests::the_security_query_async_begins_then_reports_unreachable stdout ----
XNETWORK fail -> E_NETWORK_UNREACHABLE

thread 'hle::xnetwork::tests::the_security_query_async_begins_then_reports_unreachable' (38524) panicked at crates\riptide-loader\src\hle\xnetwork.rs:350:9:
assertion `left == right` failed: begin is asynchronous and succeeds
  left: -2147023665
 right: 0
```

`-2147023665` is `0x800704CF`, `E_NETWORK_UNREACHABLE`, the synchronous
return; the test requires `0` (`S_OK`).

## Passing run

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
running 9 tests
test hle::xnetwork::tests::online_network_levels_have_a_preferred_port ... ok
test hle::xnetwork::tests::the_connectivity_level_maps_the_knob ... ok
test hle::xnetwork::tests::the_ethernet_interface_knob_is_mapped ... ok
test hle::xnetwork::tests::the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged ... ok
test hle::xnetwork::tests::the_network_unreachable_hresult_is_win32_1231 ... ok
test hle::xnetwork::tests::the_port_result_uses_the_same_value_as_the_async_work ... ok
test hle::xnetwork::tests::the_offline_hint_says_no_connectivity_and_is_initialized ... ok
test hle::xnetwork::tests::the_security_query_async_begins_then_reports_unreachable ... ok
test hle::xnetwork::tests::the_port_async_fails_offline_and_the_result_is_zero ... ok
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 394 filtered out; finished in 0.00s
```

## Review fix: pin the binding

The independent review found that the behaviour test calls `net_security_async`
directly, so it would stay green if the vtable binding reverted to `net_fail`.
The binding test above was added and watched fail with slot 8 temporarily back
on `net_fail` (the deliberate revert also makes the wrapper show as unused,
which the warnings below report):

```text
$ cargo test --locked -p riptide-loader hle::xnetwork::tests::the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged
warning: static `SECURITY_ID` is never used
warning: function `net_security_async` is never used
running 1 test
test hle::xnetwork::tests::the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged ... FAILED
thread 'hle::xnetwork::tests::the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged' (41360) panicked at crates\riptide-loader\src\hle\xnetwork.rs:381:9:
assertion `left == right` failed
  left: 0x7ff73f86ed20
 right: 0x7ff73f86e650

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 402 filtered out; finished in 0.00s
```

The left value is `net_fail`, the right value is `net_security_async`. With the
binding restored the test passes.

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 403 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.45s

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 367 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 435 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xnetwork.rs` (the slot-8 async wrapper and its
  result identity, the vtable binding, and the behaviour and binding tests)
- `docs/evidence/2026-12-07/2026-12-07-xnetwork-async-security.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No provider slot other than 8 changed, no loader ABI changed, and no game data
or GPU workload was used. The tests use only the synthetic URL
`https://example.invalid/`. `docs/hle/README.md` still describes slot 8 as
`net_fail`; claim #1368 scoped that registry out, so its refresh is a
follow-up.
