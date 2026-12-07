command: cargo test --locked -p riptide-loader hle::xnetwork
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: XNetworking slots 16/17 return a unique nonzero token with S_OK, E_INVALIDARG for a null token or callback, and true from unregister; the red-first registration tests fail against the old E_NOTIMPL behaviour, the targeted unregister test fails against a 0 return, and all pass after the wiring, with the 14 xnetwork tests, 414-test loader suite, fmt, clippy, citation, anchor, payload and evidence checks clean
title: Serve XNetworking connectivity-hint registration (#1246, claim #1380)

# Serve XNetworking connectivity-hint registration (#1246, claim #1380)

`XNetworking` slots 16 and 17 were bound to `missing::<16>` and `missing::<17>`,
so `RegisterConnectivityHintChanged` returned `E_NOTIMPL` and wrote no token. The
hint never changes offline, so a registration has no callback to deliver.

`net_register_hint_changed` now checks the callback and token pointers and
returns `E_INVALIDARG` when either is null. Otherwise it takes the next value
from `NEXT_HINT_TOKEN` (`AtomicU64`, first value 1), writes it to the caller's
token and returns `S_OK`. The counter starts at 1, so the returned token is
nonzero, and two calls get distinct values; the 64-bit counter would wrap only
after `2^64` registrations, which no process reaches. `net_unregister_hint_changed`
returns 1 (`true`). The vtable binds them at
`crates/riptide-loader/src/hle/xnetwork.rs:304-305`, and the counter and handlers
are at `crates/riptide-loader/src/hle/xnetwork.rs:225-258`.

The callback is required as in the GDK API, but it is not stored because the
offline hint never changes. A null callback is rejected before a token is
allocated; issue #1246 specifies `E_INVALIDARG` for a null token, and this
handler uses the same error for either null required pointer. The argument order
mirrors `XUserRegisterForChangeEvent`
(`crates/riptide-loader/src/hle/xuser.rs:500-532`): queue, context, callback and
token pointer, with unregister taking the token and wait. Microsoft's GDK
reference names the same queue, context, callback and token arguments for
`XNetworkingRegisterConnectivityHintChanged`, and the token and wait arguments
for the unregister call (viewed 2026-12-07):
<https://learn.microsoft.com/en-us/xbox/gdk/docs/reference/networking/xnetworking/functions/xnetworkingregisterconnectivityhintchanged?view=gdk-2604>.

## Red first

The four behaviour tests were added before the handlers:

- `hint_registration_returns_a_unique_nonzero_token`
- `hint_registration_without_a_token_is_invalid`
- `hint_unregistration_reports_true`
- `the_vtable_serves_the_hint_registration_slots`

Against the unchanged module they did not compile because the handlers did not
exist:

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
error[E0425]: cannot find function `net_register_hint_changed` in this scope
   --> crates\riptide-loader\src\hle\xnetwork.rs:394:13
    |
394 |             net_register_hint_changed(
    |             ^^^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error[E0425]: cannot find function `net_unregister_hint_changed` in this scope
   --> crates\riptide-loader\src\hle\xnetwork.rs:447:20
    |
447 |         assert_eq!(net_unregister_hint_changed(std::ptr::null(), token, 0), 1);
    |                    ^^^^^^^^^^^^^^^^^^^^^^^^^^^ not found in this scope

error: could not compile `riptide-loader` (lib test) due to 7 previous errors
```

To watch the behaviour fail rather than only the missing name, the two handlers
were then temporarily stubbed: register returned `E_NOTIMPL` without writing a
token (the old slot answer), and unregister returned 0 (a synthetic failure, not
the old `missing::<17>` answer, whose `E_NOTIMPL` low byte would read as true).
The token and null-token tests failed. The unregistration test also failed, but
at its register precondition, so that run did not reach the unregister return:

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
test hle::xnetwork::tests::hint_registration_returns_a_unique_nonzero_token ... FAILED
test hle::xnetwork::tests::hint_registration_without_a_token_is_invalid ... FAILED
test hle::xnetwork::tests::hint_unregistration_reports_true ... FAILED

---- hle::xnetwork::tests::hint_registration_returns_a_unique_nonzero_token stdout ----
assertion `left == right` failed
  left: -2147467263
 right: 0

---- hle::xnetwork::tests::hint_registration_without_a_token_is_invalid stdout ----
assertion `left == right` failed
  left: -2147467263
 right: -2147024809

test result: FAILED. 10 passed; 3 failed; 0 ignored; 0 measured; 400 filtered out; finished in 0.00s
```

`-2147467263` is `0x80004001`, `E_NOTIMPL`; `-2147024809` is `0x80070057`,
`E_INVALIDARG`.

### Unregister red

To observe the unregister return itself, register was kept real and only
unregister was temporarily changed to 0. The test reached the final assertion:

```text
$ cargo test --locked -p riptide-loader hle::xnetwork::tests::hint_unregistration_reports_true
test hle::xnetwork::tests::hint_unregistration_reports_true ... FAILED

thread 'hle::xnetwork::tests::hint_unregistration_reports_true' panicked at crates\riptide-loader\src\hle\xnetwork.rs:500:9:
assertion `left == right` failed
  left: 0
 right: 1

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 413 filtered out; finished in 0.00s
```

### Review fix: reject a null callback

The review found that the first version accepted a null callback. The test
`hint_registration_without_a_callback_is_invalid` was added before the check.
Against the handler without the check it returned `S_OK` and wrote token 1:

```text
$ cargo test --locked -p riptide-loader hle::xnetwork::tests::hint_registration_without_a_callback_is_invalid
XNETWORK register-hint-changed first call -> token 1

thread 'hle::xnetwork::tests::hint_registration_without_a_callback_is_invalid' panicked at crates\riptide-loader\src\hle\xnetwork.rs:470:9:
assertion `left == right` failed
  left: 0
 right: -2147024809

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 413 filtered out; finished in 0.00s
```

With the check in place the call returns `E_INVALIDARG` and leaves the token
untouched. The stub was removed and the green run below is the same source as the
final change.

## Passing run

```text
$ cargo test --locked -p riptide-loader hle::xnetwork
running 14 tests
test hle::xnetwork::tests::hint_registration_returns_a_unique_nonzero_token ... ok
test hle::xnetwork::tests::hint_registration_without_a_callback_is_invalid ... ok
test hle::xnetwork::tests::hint_registration_without_a_token_is_invalid ... ok
test hle::xnetwork::tests::hint_unregistration_reports_true ... ok
test hle::xnetwork::tests::the_vtable_serves_the_hint_registration_slots ... ok
test hle::xnetwork::tests::the_network_unreachable_hresult_is_win32_1231 ... ok
test hle::xnetwork::tests::the_offline_hint_says_no_connectivity_and_is_initialized ... ok
test hle::xnetwork::tests::the_connectivity_level_maps_the_knob ... ok
test hle::xnetwork::tests::online_network_levels_have_a_preferred_port ... ok
test hle::xnetwork::tests::the_port_result_uses_the_same_value_as_the_async_work ... ok
test hle::xnetwork::tests::the_port_async_fails_offline_and_the_result_is_zero ... ok
test hle::xnetwork::tests::the_security_query_async_begins_then_reports_unreachable ... ok
test hle::xnetwork::tests::the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged ... ok
test hle::xnetwork::tests::the_ethernet_interface_knob_is_mapped ... ok

test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 400 filtered out; finished in 0.00s
```

The registration tests pass a null optional queue and context, and a dangling
non-null callback pointer. The callback is never invoked. The null-callback test
passes a null callback and asserts that no token is written.

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 414 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.54s

$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 440 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

$ git diff --check HEAD^..HEAD
(exit 0)
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xnetwork.rs` (slots 16 and 17, the null
  callback/token checks, their tests and the vtable bindings; slots 18-20 remain
  `missing`, and no other slot, the hint value or the loader ABI changed)
- `docs/evidence/2026-12-07/2026-12-07-xnetwork-hint-registration.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No game data and no GPU workload were used. `docs/hle/README.md` still counts
slots 16-17 as stubs; claim #1380 scoped the registry out, so its refresh is a
follow-up.
