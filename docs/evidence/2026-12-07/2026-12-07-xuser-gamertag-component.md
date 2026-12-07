command: cargo test --locked -p riptide-loader hle::xuser
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: component 2 returns a single NUL and components 0/1/3 return the tag; the two component-2 tests fail against the old all-components tag and pass after the split, with the 5 xuser tests (also under RIPTIDE_GAMERTAG=Tester), the 404-test loader suite, fmt, clippy, evidence, citation, anchor and payload checks clean
title: Answer the modern-suffix gamertag component (#1243, claim #1363)

# Answer the modern-suffix gamertag component (#1243, claim #1363)

`crates/riptide-loader/src/hle/xuser.rs:544-581` ignored the component argument,
so components 0-3 all returned the tag. Component 2 is the modern suffix, which
this offline user does not have; it now returns a single NUL. Components 0
(classic), 1 (modern) and 3 (unique modern) keep the tag. The `size`/`used`
contract is unchanged: `used` is the payload length plus one, it is written
before the buffer is inspected, and a short buffer returns
`E_INSUFFICIENT_BUFFER` with `used` still set.

The change is the component split in `user_get_gamertag` plus three tests at
`crates/riptide-loader/src/hle/xuser.rs:750-832`. The tag test covers components
0, 1 and 3 and takes its expected bytes from `gamertag()`, so a configured
`RIPTIDE_GAMERTAG` works; it pins the literal `b"Player\0"` when the variable is
unset. The component-2 tests pin the single-NUL payload, the zero-size short
buffer, and the null-out query. No provider slot, vtable entry or loader ABI
changed.

## Red against the old behavior

The final tests were run with the one-line split temporarily reverted to
`let tag = gamertag();`. Both component-2 tests failed on the old tag length,
7, instead of the suffix length, 1; the tag test passed because the old code
returned the tag for every component:

```text
$ cargo test --locked -p riptide-loader hle::xuser::tests::gamertag -- --nocapture
running 3 tests
XUSER get-gamertag first call

thread 'hle::xuser::tests::gamertag_component_two_keeps_the_size_contract' (40756) panicked at crates\riptide-loader\src\hle\xuser.rs:812:9:
assertion `left == right` failed
  left: 7
 right: 1
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace

thread 'hle::xuser::tests::gamertag_component_two_returns_only_a_nul_suffix' (25476) panicked at crates\riptide-loader\src\hle\xuser.rs:791:9:
assertion `left == right` failed
  left: 7
 right: 1
test hle::xuser::tests::gamertag_tag_components_return_the_tag ... ok
test hle::xuser::tests::gamertag_component_two_keeps_the_size_contract ... FAILED
test hle::xuser::tests::gamertag_component_two_returns_only_a_nul_suffix ... FAILED

failures:

failures:
    hle::xuser::tests::gamertag_component_two_keeps_the_size_contract
    hle::xuser::tests::gamertag_component_two_returns_only_a_nul_suffix

test result: FAILED. 1 passed; 2 failed; 0 ignored; 0 measured; 401 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-loader --lib`
```

## Passing run

```text
$ cargo test --locked -p riptide-loader hle::xuser
running 5 tests
test hle::xuser::tests::change_registration_succeeds ... ok
test hle::xuser::tests::gamertag_component_two_keeps_the_size_contract ... ok
test hle::xuser::tests::gamertag_component_two_returns_only_a_nul_suffix ... ok
test hle::xuser::tests::gamertag_tag_components_return_the_tag ... ok
test hle::xuser::tests::the_offline_user_answers_the_essential_slots ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 399 filtered out; finished in 0.00s
```

The same suite with a configured tag, to prove the literal default assertion is
not an environment trap:

```text
$ $env:RIPTIDE_GAMERTAG='Tester'; cargo test --locked -p riptide-loader hle::xuser
running 5 tests
test hle::xuser::tests::change_registration_succeeds ... ok
test hle::xuser::tests::gamertag_component_two_returns_only_a_nul_suffix ... ok
test hle::xuser::tests::the_offline_user_answers_the_essential_slots ... ok
test hle::xuser::tests::gamertag_component_two_keeps_the_size_contract ... ok
test hle::xuser::tests::gamertag_tag_components_return_the_tag ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 399 filtered out; finished in 0.00s
```

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 404 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.28s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.52s

$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 435 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 367 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xuser.rs` (the component split and the three
  tests)
- `docs/evidence/2026-12-07/2026-12-07-xuser-gamertag-component.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No game data and no GPU workload were used.
