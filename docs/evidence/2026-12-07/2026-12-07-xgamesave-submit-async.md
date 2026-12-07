command: cargo test --locked -p riptide-loader hle::xgamesave
date: 2026-12-07
host: Microsoft Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: slots 28/29 commit the update once through slot 27's path, complete S_OK with a zero-size result, and a second submit of the consumed handle fails; the new test was red on E_NOTIMPL before the change and the 423-test loader suite, fmt, clippy and repository checks pass
title: Submit updates through XGameSave async slots 28/29 (#1245, claim #1397)

# Submit updates through XGameSave async slots 28/29 (#1245, claim #1397)

At `upstream/master`, slots 28/29 were `missing::<28>`/`missing::<29>`, so
`XGameSaveSubmitUpdateAsync`/`Result` returned `E_NOTIMPL`. They now point at
`save_submit_async`/`save_submit_result`
(`crates/riptide-loader/src/hle/xgamesave.rs:694-695`). Slot 28 calls
`save_submit`, the same function slot 27 serves
(`crates/riptide-loader/src/hle/xgamesave.rs:567-598`), so the update handle is
consumed once and its writes reach disk before the call starts; it then
completes through `xasync::finished` with the static `SUBMIT_ID`
(`crates/riptide-loader/src/hle/xgamesave.rs:600-622`). Slot 29 takes the call
through `XAsyncGetResult` with a zero-size result and no buffer
(`crates/riptide-loader/src/hle/xgamesave.rs:624-634`). Slot 27 and the rest of
the vtable are unchanged (`crates/riptide-loader/src/hle/xgamesave.rs:665-699`).

## Red before the slot is served

The test was added before the vtable entries changed. It builds a container, an
update and one write, then submits through slot 28. Slot 28 was still `missing`,
so the first assertion failed with `-2147467263` (`0x80004001`, `E_NOTIMPL`).

```text
$ cargo test --locked -p riptide-loader hle::xgamesave::tests::submit_update_async -- --nocapture
running 1 test
thread 'hle::xgamesave::tests::submit_update_async_commits_once_and_its_result_takes_it' (39556) panicked at crates\riptide-loader\src\hle\xgamesave.rs:948:13:
assertion `left == right` failed
  left: -2147467263
 right: 0
test hle::xgamesave::tests::submit_update_async_commits_once_and_its_result_takes_it ... FAILED

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 422 filtered out; finished in 0.00s

error: test failed, to rerun pass `-p riptide-loader --lib`
```

## Passing run

```text
$ cargo test --locked -p riptide-loader hle::xgamesave -- --nocapture --test-threads=1
running 9 tests
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=2 deletes=0
container-info last_modified_time=1700000100
test hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime ... ok
XGAMESAVE init (sync) ok
test hle::xgamesave::tests::container_info_reports_zero_for_an_empty_container ... ok
test hle::xgamesave::tests::encode_round_trips_and_protects_the_dot ... ok
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0
test hle::xgamesave::tests::init_write_submit_read_back_through_the_files ... ok
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0
test hle::xgamesave::tests::read_blob_data_handles_empty_and_malformed_requests ... ok
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0
test hle::xgamesave::tests::read_blob_data_rejects_a_short_or_null_buffer ... ok
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0
test hle::xgamesave::tests::read_blob_data_reports_an_unknown_blob ... ok
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=2 deletes=0
test hle::xgamesave::tests::read_blob_data_round_trips_named_and_all_blobs ... ok
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0
test hle::xgamesave::tests::submit_update_async_commits_once_and_its_result_takes_it ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 414 filtered out; finished in 0.02s

     Running tests\static_tls.rs (target\debug\deps\static_tls-2342cdae00a8be05.exe)

running 0 tests

test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.00s
```

The new test pins slot 28 `S_OK`, the wait path `S_OK`, a zero result size,
slot 29 `S_OK`, the blob on disk, a second submit of the consumed handle
`E_FAIL`, a null block `E_POINTER`, and a null result block `E_INVALIDARG`.

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 423 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.68s

$ python tools/citation-check.py
citation-check: checked 447 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 446 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 378 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xgamesave.rs` (slots 28/29 and the new test)
- `docs/evidence/2026-12-07/2026-12-07-xgamesave-submit-async.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

Slot 27 and the rest of the provider surface are unchanged. No game data, no
GPU workload and no title launch were used.
