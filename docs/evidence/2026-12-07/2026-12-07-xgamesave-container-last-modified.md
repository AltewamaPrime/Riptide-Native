command: cargo test --locked -p riptide-loader hle::xgamesave
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: ContainerInfo.last_modified_time now carries the newest blob file's mtime as i64 UNIX seconds and is 0 only when no blob metadata can be read; the red test failed on the hard-coded 0 and passes at 1700000100, the newer of two deliberately distinct blob mtimes, with blob_count, total_size and needs_sync unchanged and the loader suite, fmt, clippy, citation, anchor, payload-guard and evidence checks clean
title: Report last_modified_time in XGameSave container info (#1248, claim #1390)

# Report last_modified_time in XGameSave container info (#1248, claim #1390)

`crates/riptide-loader/src/hle/xgamesave.rs` built `ContainerInfo` with
`last_modified_time: 0`. The field is i64 UNIX seconds. `blob_files` now carries
each blob file's optional mtime beside its path, decoded name and size, and
`emit_container` reports the newest known value:

- The newest `modified()` time across the container's blob files wins.
- A file whose metadata cannot be read contributes no value.
- The field is 0 only when no blob file has a readable mtime, including an empty
  container.
- Whole pre-epoch seconds are negative; sub-second pre-epoch values truncate
  toward zero.
- `blob_count`, `total_size` and `needs_sync` are unchanged.
- `.display` and `~` files are still not blobs, so they do not contribute an
  mtime.

## Red first

The test was written before the implementation. It writes `alpha` and `beta`
through `save_create_update` / `save_write` / `save_submit`, sets deliberately
distinct mtimes on the two stored files (alpha older at 1700000000, beta newer
at 1700000100), enumerates the store through `save_enum_containers`, and
records the callback's `blob_count`, `total_size`, `last_modified_time` and
`needs_sync`.

```text
$ cargo test --locked -p riptide-loader hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime -- --nocapture --exact
running 1 test
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=2 deletes=0

thread 'hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime' (33824) panicked at crates\riptide-loader\src\hle\xgamesave.rs:977:13:
assertion `left == right` failed
  left: 0
 right: 1700000100
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
test hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime ... FAILED

failures:

failures:
    hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 418 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-loader --lib`
```

The failure is the hard-coded 0. The count, size and `needs_sync` assertions
already held. Because the two mtimes differ, the exact equality also fails for
a first, minimum or arbitrary-file selection, not only for the constant.

## Passing run

The same test after the implementation reports the newer blob's mtime,
1700000100, with both blobs counted:

```text
$ cargo test --locked -p riptide-loader hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime -- --nocapture --exact
running 1 test
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=2 deletes=0
container-info last_modified_time=1700000100
test hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 418 filtered out; finished in 0.00s
```

The empty-container case reaches the same callback through
`XGameSaveGetContainerInfo` and keeps every field at zero:

```text
$ cargo test --locked -p riptide-loader hle::xgamesave::tests::container_info_reports_zero_for_an_empty_container -- --exact
running 1 test
test hle::xgamesave::tests::container_info_reports_zero_for_an_empty_container ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 418 filtered out; finished in 0.00s
```

The xgamesave tests together:

```text
$ cargo test --locked -p riptide-loader hle::xgamesave
running 8 tests
test hle::xgamesave::tests::encode_round_trips_and_protects_the_dot ... ok
test hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime ... ok
test hle::xgamesave::tests::init_write_submit_read_back_through_the_files ... ok
test hle::xgamesave::tests::read_blob_data_reports_an_unknown_blob ... ok
test hle::xgamesave::tests::container_info_reports_zero_for_an_empty_container ... ok
test hle::xgamesave::tests::read_blob_data_handles_empty_and_malformed_requests ... ok
test hle::xgamesave::tests::read_blob_data_rejects_a_short_or_null_buffer ... ok
test hle::xgamesave::tests::read_blob_data_round_trips_named_and_all_blobs ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 411 filtered out; finished in 0.02s
```

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 419 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.28s

$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 442 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)
```

The index and evidence header checks:

```text
$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xgamesave.rs` (the mtime carried through
  `blob_files`, the `emit_container` field and two callback tests; no other
  slot, field or loader ABI change)
- `docs/evidence/2026-12-07/2026-12-07-xgamesave-container-last-modified.md`
  (this file)
- `docs/evidence/INDEX.md` (regenerated)

No game data and no GPU workload were used. Tests use synthetic names and
payloads only.
