command: cargo test --locked -p riptide-loader hle::xuser
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: slots 21/22 begin a granted async with no result data; the new test fails with E_NOTIMPL against the missing slots and passes after the change, with the 411-test loader suite (after merging upstream/master), fmt, clippy, citation, anchor, evidence and payload checks clean
title: Serve the privilege UI async and result (#1247, claim #1374)

# Serve the privilege UI async and result (#1247, claim #1374)

`crates/riptide-loader/src/hle/xuser.rs:693-694` served slots 21/22 with
`missing`, so `XUserResolvePrivilegeWithUiAsync` returned `E_NOTIMPL`. The two
slots now call `user_resolve_privilege_async` and
`user_resolve_privilege_result`
(`crates/riptide-loader/src/hle/xuser.rs:500-533`). The async checks the handle,
begins through `xasync::finished`, and completes `S_OK` with a zero result size,
which matches `user_check_privilege` granting every privilege
(`crates/riptide-loader/src/hle/xuser.rs:466-491`). The result takes the call
with the same identity and no buffer. Because the result is zero-size,
`XAsyncGetResult` returns its status before checking the identity
(`crates/riptide-loader/src/hle/xasync.rs:829-835`); the same identity is passed
for symmetry. Token slots 23-32 and sign-out slots 47-49
are unchanged and pinned by `crates/riptide-loader/src/hle/xuser.rs:944-952`.

## Red before the slots are served

The red run uses a scratch worktree at this commit with only the two vtable
entries reverted to `missing`; the committed test and implementation helpers are
otherwise unchanged. The begin assertion failed: `-2147467263` is
`0x80004001` (`E_NOTIMPL`).

```text
$ git worktree add --detach <scratch> HEAD
$ # revert only VTABLE slots 21/22 to missing::<21>/missing::<22>
$ cargo test --locked -p riptide-loader hle::xuser::tests::resolve_privilege -- --nocapture
running 1 test
thread 'hle::xuser::tests::resolve_privilege_async_completes_and_its_result_takes_it' (42852) panicked at crates\riptide-loader\src\hle\xuser.rs:910:9:
assertion `left == right` failed
  left: -2147467263
 right: 0
test hle::xuser::tests::resolve_privilege_async_completes_and_its_result_takes_it ... FAILED

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 407 filtered out; finished in 0.00s
```

## Passing run

```text
$ cargo test --locked -p riptide-loader hle::xuser -- --nocapture --test-threads=1
running 7 tests
test hle::xuser::tests::change_registration_succeeds ... XUSER register-for-change first call -> token 1, callback=0x1 context=0x0
XUSER unregister-for-change first call -> true
ok
test hle::xuser::tests::gamertag_component_two_keeps_the_size_contract ... XUSER get-gamertag first call
ok
test hle::xuser::tests::gamertag_component_two_returns_only_a_nul_suffix ... ok
test hle::xuser::tests::gamertag_tag_components_return_the_tag ... ok
test hle::xuser::tests::resolve_privilege_async_completes_and_its_result_takes_it ... XUSER resolve-privilege-with-ui first call -> granted, begin hr=0x00000000
ok
test hle::xuser::tests::the_offline_user_answers_the_essential_slots ... XUSER get-id first call
XUSER get-state first call -> SignedIn
XUSER check-privilege first call -> granted
ok
test hle::xuser::tests::the_privilege_async_leaves_the_token_and_sign_out_slots_alone ... ok

test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 401 filtered out; finished in 0.00s
```

The new test pins the acceptance points: slot 21 returns `S_OK` on a zeroed
block, the non-blocking `XAsyncGetStatus` and the wait path both return `S_OK`,
`XAsyncGetResultSize` reports 0, slot 22 returns `S_OK`, and a null block returns
`E_INVALIDARG` from both slots. It also rejects a null handle and a closed handle
with `E_INVALIDARG`. The second test pins slots 23-32 and 47-49 to their previous
entries.

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 411 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.49s

$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 440 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 372 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xuser.rs` (slots 21/22 and the two tests)
- `docs/evidence/2026-12-07/2026-12-07-xuser-privilege-async.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No game data, no GPU workload and no title launch were used.
