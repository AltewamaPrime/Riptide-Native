command: cargo test --locked -p riptide-loader hle::xasync
date: 2026-12-07
host: Microsoft Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the waiter names are now in METHOD_NAMES, both claims exist with arity 6 and 2, the guard test fails on a missing or wrong-arity claim, and all 26 xasync tests plus the 449-test loader suite pass
title: Add the XTaskQueue waiter signature claims (#1417, claim #1420)

# Add the XTaskQueue waiter signature claims (#1417, claim #1420)

#1401 added the `XTaskQueueRegisterWaiter` and `XTaskQueueUnregisterWaiter`
handlers and bound them at vtable slots 0xa0/0xa8, but left `METHOD_NAMES`
unchanged. The guard test iterates `METHOD_NAMES`, so it passed without checking
either method. This change lists both names, adds one `SignatureClaim` per name,
and asserts the two arities in the guard test.

The handlers are at
`crates/riptide-loader/src/hle/xasync.rs:549-572` (register) and `:576-580`
(unregister). The vtable slots are at `:1286-1287`. The names are added to
`METHOD_NAMES` at `:1301-1326`, and the guard test is at `:1334-1349`.

## Header parameter order

The order comes from the #1401 evidence,
`docs/evidence/2026-12-07/2026-12-07-xasync-waiter-registration.md:30-52`,
which checked it against two Microsoft sources on 2026-12-07:

- Microsoft Learn, `XTaskQueueRegisterWaiter` and
  `XTaskQueueUnregisterWaiter` (`view=gdk-2610`):
  `XTaskQueueHandle queue, XTaskQueuePort port, HANDLE waitHandle, void*
  callbackContext, XTaskQueueCallback* callback, XTaskQueueRegistrationToken*
  token`; unregister takes `XTaskQueueHandle queue,
  XTaskQueueRegistrationToken token`.
- Microsoft's `Include/XTaskQueue.h` in `microsoft/libHttpClient` at
  `a91d4592d0c8708ffc73fa08f4eb25601971dbe9`, register at lines 264-271 and
  unregister at lines 278-281.

The Rust handlers take the same six and two arguments, with the registration
token represented as a pointer to `u64` on register and `u64` by value on
unregister, matching the existing monitor slots.

## Red first

The two names were added to `METHOD_NAMES` and the arity assertions to the guard
test before either claim existed:

```text
$ cargo test --locked -p riptide-loader hle::xasync::tests::every_provider_method_has_a_signature_claim
running 1 test
test hle::xasync::tests::every_provider_method_has_a_signature_claim ... FAILED
thread 'hle::xasync::tests::every_provider_method_has_a_signature_claim' (45844) panicked at crates\riptide-loader\src\hle\xasync.rs:1337:13:
XTaskQueueRegisterWaiter has no signature claim
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 448 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-loader --lib`
```

The arity check was proved non-vacuous by temporarily setting the register claim
to `arity: 5` and running the same test:

```text
$ cargo test --locked -p riptide-loader hle::xasync::tests::every_provider_method_has_a_signature_claim
running 1 test
test hle::xasync::tests::every_provider_method_has_a_signature_claim ... FAILED
thread 'hle::xasync::tests::every_provider_method_has_a_signature_claim' (40980) panicked at crates\riptide-loader\src\hle\xasync.rs:1347:13:
assertion `left == right` failed: XTaskQueueRegisterWaiter has the wrong arity
  left: 5
 right: 6
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 448 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-loader --lib`
```

The arity was restored to 6 before the passing runs below.

## Passing runs

```text
$ cargo test --locked -p riptide-loader hle::xasync
running 26 tests
test result: ok. 26 passed; 0 failed; 0 ignored; 0 measured; 423 filtered out; finished in 0.23s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 1 filtered out; finished in 0.00s
```

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 449 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.79s

$ python tools/citation-check.py
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 454 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 4 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

$ git diff --check HEAD^..HEAD
(exit 0)
```

These counts are at base `upstream/master` `f76bfb15`.

## Scope

Changed:

- `crates/riptide-loader/src/hle/xasync.rs` (`METHOD_NAMES` and the guard test;
  no handler or vtable change)
- `crates/riptide-loader/src/bind.rs` (two `SignatureClaim` entries)
- `docs/evidence/2026-12-07/2026-12-07-xasync-waiter-claims.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No other claim, crate, game data or GPU workload was touched. The stop condition
does not apply: both methods are implemented vtable slots, so they belong in the
claim-guarded surface.
