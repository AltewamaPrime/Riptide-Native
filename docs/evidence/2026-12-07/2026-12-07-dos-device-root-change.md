command: cargo test --locked -p riptide-loader mounts
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D and NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: a changed Y: root now leaves no DOS device definition after unmount; QueryDosDeviceW reports ERROR_FILE_NOT_FOUND, the same-root idempotence test still passes, and the 400-test riptide-loader suite, fmt, clippy, evidence, citation, anchor and payload checks are clean
title: Fully remove a DOS device when its root changed (#767, claim #1340)

# Fully remove a DOS device when its root changed (#767, claim #1340)

`mount_at` pushes a new definition onto the local MS-DOS device namespace when
the requested root differs from the current one. `unmount_at` removed exactly
one definition with `DDD_REMOVE_DEFINITION | DDD_RAW_TARGET_PATH` and a null
target, which pops only the newest entry. After `mount_at('Y', A)` then
`mount_at('Y', B)`, the unmount removed `B` and left `A` behind.

## Change

`query_definitions` reads the stack with `QueryDosDeviceW` and treats
`ERROR_FILE_NOT_FOUND` as an unmapped device. `unmount_at` pops one definition
per observed entry, then reads the stack back and refuses to return `Ok` while
a definition remains. A repeat unmount is still `Ok`. `mount_at` is unchanged:
an identical root is still reused without pushing another definition.

The drain removes every definition for the letter, not only one this `Mounts`
created: the red run's stack held five roots left by earlier test processes,
and issue #767 explicitly permits draining the stack. On a host that already
maps `Y:`, `unmount_at` still removes the loader's definitions but reports the
system mapping that remains; `Mounts::drop` ignores that result.

The three tests that mount `Y:` share a mutex because the local DOS device
namespace is shared across processes. Each test also skips a `Y:` that already
has a definition, so a host drive or another process's mapping is not fought.

## Red first

The new test mounts `Y:` on `first`, redefines it to `second`, unmounts, and
asserts `QueryDosDeviceW('Y:')` returns 0 with `ERROR_FILE_NOT_FOUND`. Before the
change it failed on the old root that `unmount_at` left behind:

```text
$ cargo test --locked -p riptide-loader mounts::tests::a_root_change_leaves_no_definition_after_unmount -- --nocapture
running 1 test
thread 'mounts::tests::a_root_change_leaves_no_definition_after_unmount' (29272) panicked at crates\riptide-loader\src\mounts.rs:242:9:
assertion `left == right` failed: unmount must drain every Y: definition, not just the newest: \??\C:\Users\Usuario\AppData\Local\Temp\riptide-root-change-34128\first \??\C:\Users\Usuario\AppData\Local\Temp\riptide-mount-31612 ...
  left: 373
 right: 0
test mounts::tests::a_root_change_leaves_no_definition_after_unmount ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 399 filtered out; finished in 0.00s
```

This is an excerpt from the red run: the definitions list is elided, and it
listed the first root plus five earlier `riptide-mount-*` roots. The quoted
line number is from the pre-refactor test revision; the committed test keeps
the same assertion at a later line. The stack from earlier test processes shows
the local namespace outlives one process; the drain removes those too.

## Passing run

```text
$ cargo test --locked -p riptide-loader mounts
running 5 tests
test mounts::tests::a_relative_root_is_made_absolute ... ok
test mounts::tests::a_free_letter_maps_to_a_directory_and_unmaps ... ok
test mounts::tests::mounting_the_same_root_twice_is_idempotent ... ok
test mounts::tests::the_fixed_letters_mount_the_package_and_temp ... ok
test mounts::tests::a_root_change_leaves_no_definition_after_unmount ... ok
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 395 filtered out; finished in 0.00s
```

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 400 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.74s

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 358 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 424 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)
```

## Scope

Changed:

- `crates/riptide-loader/src/mounts.rs` (the drain, the query helper, and the
  root-change test)
- `docs/evidence/2026-12-07/2026-12-07-dos-device-root-change.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No game data or GPU workload was used.
