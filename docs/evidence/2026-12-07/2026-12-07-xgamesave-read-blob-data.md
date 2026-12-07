command: cargo test --locked -p riptide-loader hle::xgamesave
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: slot 20 resolves a container handle, reads named blobs (all when the name array is null) and packs 24-byte XGameSaveBlob entries with name, size and data pointers, returning 0x80830007 for a short or null buffer and 0x80830008 for an unknown name; the four read tests fail against missing::<20> and pass after the wiring, with the 419-test loader suite, fmt, clippy, citation, anchor, payload-guard and evidence checks clean
title: Read stored XGameSave blobs through slot 20 (#1241, claim #1393)

# Read stored XGameSave blobs through slot 20 (#1241, claim #1393)

`crates/riptide-loader/src/hle/xgamesave.rs` served every XGameSave slot except the
blob read. Slot 20 is now `save_read_blobs`: it resolves the container handle,
reads each requested blob (every file when the name array is null, sorted by
name) and writes the caller's `XGameSaveBlob` records. The feature first landed
under claim #1373, the review fixes under claim #1382, and this final named-order
re-land under claim #1393.

## Container and buffer layout

The container handle is the `usize` returned by `XGameSaveCreateContainer`,
resolved through the existing `Handle::Container` map entry. A named read uses
the caller's order; an all-blobs read takes `blob_files` and sorts by decoded
name. The caller's single buffer holds the packed records the GDK documents:
the entry array first, then each name with its NUL and each payload, with no
padding.

| Offset | Field | Size |
| --- | --- | --- |
| +0 | `info.name` pointer into the same buffer | 8 |
| +8 | `info.size` (`u32` blob length) | 4 |
| +12 | padding | 4 |
| +16 | `data` pointer into the same buffer | 8 |

`const _: () = assert!(std::mem::size_of::<Blob>() == 24);` pins the entry width.
The required buffer size is `count * 24 + sum(name length + 1 + payload length)`,
matching the GDK's `_GetContainerBlobsDataSize` example.

## Error codes

- `0x80830007` (`E_GS_PROVIDED_BUFFER_TOO_SMALL`) when the buffer is null or
  shorter than the packed size; the blob count is left untouched.
- `0x80830008` (`E_GS_BLOB_NOT_FOUND`) for a requested name with no stored file,
  checked before the buffer size so a missing name is reported even with a short
  buffer.
- The blob count is written only on success.

## Red against the missing slot

The four tests below were run with only the vtable slot put back to
`missing::<20>`; the tests and the implementation were unchanged. `missing`
returns `0x80004001` (`E_NOTIMPL`, shown as `-2147467263`), so every read failed
before the slot was wired. The blobs were written through the existing
`save_create_update` / `save_write` / `save_submit` path in all four tests.

```text
$ cargo test --locked -p riptide-loader hle::xgamesave::tests::read_blob_data
running 4 tests
test hle::xgamesave::tests::read_blob_data_handles_empty_and_malformed_requests ... FAILED
test hle::xgamesave::tests::read_blob_data_rejects_a_short_or_null_buffer ... FAILED
test hle::xgamesave::tests::read_blob_data_reports_an_unknown_blob ... FAILED
test hle::xgamesave::tests::read_blob_data_round_trips_named_and_all_blobs ... FAILED

failures:

---- hle::xgamesave::tests::read_blob_data_handles_empty_and_malformed_requests stdout ----
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0

thread 'hle::xgamesave::tests::read_blob_data_handles_empty_and_malformed_requests' (37912) panicked at crates\riptide-loader\src\hle\xgamesave.rs:1227:13:
assertion `left == right` failed
  left: -2147467263
 right: 0

---- hle::xgamesave::tests::read_blob_data_rejects_a_short_or_null_buffer stdout ----
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0

thread 'hle::xgamesave::tests::read_blob_data_rejects_a_short_or_null_buffer' (41904) panicked at crates\riptide-loader\src\hle\xgamesave.rs:1162:13:
assertion `left == right` failed
  left: -2147467263
 right: -2138898425

---- hle::xgamesave::tests::read_blob_data_reports_an_unknown_blob stdout ----
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=1 deletes=0

thread 'hle::xgamesave::tests::read_blob_data_reports_an_unknown_blob' (42540) panicked at crates\riptide-loader\src\hle\xgamesave.rs:1343:13:
assertion `left == right` failed
  left: -2147467263
 right: -2138898424

---- hle::xgamesave::tests::read_blob_data_round_trips_named_and_all_blobs stdout ----
XGAMESAVE init (sync) ok
XGAMESAVE submit writes=2 deletes=0

thread 'hle::xgamesave::tests::read_blob_data_round_trips_named_and_all_blobs' (31788) panicked at crates\riptide-loader\src\hle\xgamesave.rs:1075:13:
assertion `left == right` failed
  left: -2147467263
 right: 0

failures:
    hle::xgamesave::tests::read_blob_data_handles_empty_and_malformed_requests
    hle::xgamesave::tests::read_blob_data_rejects_a_short_or_null_buffer
    hle::xgamesave::tests::read_blob_data_reports_an_unknown_blob
    hle::xgamesave::tests::read_blob_data_round_trips_named_and_all_blobs

test result: FAILED. 0 passed; 4 failed; 0 ignored; 0 measured; 415 filtered out; finished in 0.01s
error: test failed, to rerun pass `-p riptide-loader --lib`
```

## Passing run

```text
$ cargo test --locked -p riptide-loader hle::xgamesave
running 8 tests
test hle::xgamesave::tests::encode_round_trips_and_protects_the_dot ... ok
test hle::xgamesave::tests::container_info_reports_two_blobs_and_the_newest_mtime ... ok
test hle::xgamesave::tests::read_blob_data_rejects_a_short_or_null_buffer ... ok
test hle::xgamesave::tests::init_write_submit_read_back_through_the_files ... ok
test hle::xgamesave::tests::read_blob_data_handles_empty_and_malformed_requests ... ok
test hle::xgamesave::tests::container_info_reports_zero_for_an_empty_container ... ok
test hle::xgamesave::tests::read_blob_data_reports_an_unknown_blob ... ok
test hle::xgamesave::tests::read_blob_data_round_trips_named_and_all_blobs ... ok

test result: ok. 8 passed; 0 failed; 0 ignored; 0 measured; 411 filtered out; finished in 0.02s
```

The round-trip test writes `Beta` then `alpha` and makes two named calls, with
`[alpha, Beta]` and the reversed `[Beta, alpha]`; both keep the caller's order.
NTFS enumerates `alpha` before `Beta` case-insensitively and bytewise sorting puts
`Beta` first, so neither the directory order nor the sort can satisfy both named
calls. The null-name read returns the bytewise-sorted `[Beta, alpha]`. It asserts
the name, size and bytes of each 24-byte record, and every buffer carries `0xa5`
guards before and after the exact required size. The short-buffer test calls slot
20 with a 1-byte buffer, with `need - 1` bytes, and with a null buffer, expecting
`0x80830007` each time, asserting the unchanged count, the untouched 1-byte
buffer, and that the whole `need - 1` buffer and its guards remain `0xa5`. The
edge-case test covers an empty blob whose 24-byte record names a pointer inside
the buffer and a zero-size data pointer exactly at the buffer end, an empty
container read with a null name array, a null count pointer, a null entry in the
name array, and a provider handle passed as the container, with the error paths
leaving their buffer all guard bytes. The unknown-name test asks for `missing`
with both a large buffer and a 1-byte buffer and expects `0x80830008` both times,
so a missing name is reported before the buffer size.

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 419 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 2.96s

$ python tools/citation-check.py
citation-check: checked 447 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 444 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

$ git diff --check
(exit 0)
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xgamesave.rs` (the four read tests only;
  `save_read_blobs` and its comment are unchanged from master, and no other slot
  or the loader ABI changed)
- `docs/evidence/2026-12-07/2026-12-07-xgamesave-read-blob-data.md` (this file)
- `docs/evidence/INDEX.md` (regenerated; the title now names claim #1393)

`docs/hle/README.md:36,48` still lists slot 20 as a stub and XGameSave as
`19/33` implemented. That registry row and its slot note need a docs follow-up;
updating them is outside this claim's file scope, so this change does not widen
into that file.

No game data and no GPU workload were used.
