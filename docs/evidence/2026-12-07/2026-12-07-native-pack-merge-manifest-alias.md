command: cargo test --locked -p riptide-render
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: A merge-manifest output that aliases a row container is refused with exit 2 before the merge; the new unit and integration tests fail when the row loop is dropped, and the crate suite, fmt, clippy, evidence, citation, anchor and payload checks pass
title: Refuse a merge-manifest output that aliases a row container (#1233, claim #1295)

# Refuse a merge-manifest output that aliases a row container (#1233, claim #1295)

`reject_aliases` compared a `--merge` output with every container
(`crates/riptide-render/src/bin/native_pack.rs:526-533` at `1380361`) but the
`MergeManifest` arm checked only the existing pack and the manifest file. A row
naming the output path was read by `manifest_row_outcome` and then overwritten
when `merge_manifest` wrote the merged pack (`:1083`), destroying an input.

## Change

The `MergeManifest` arm now reads the manifest once and parses every row with
the same `manifest_row` helper the merge uses
(`crates/riptide-render/src/bin/native_pack.rs:535-575`; helper at `:845-859`).
A read failure is returned with the merge's existing
`NATIVE-PACK read manifest` message, so a transient failure cannot skip the
guard. A row whose canonical path equals `canonical_output(output)` is refused
through the existing `run` error path, before `merge_manifest` reads anything:

```text
NATIVE-PACK output <path> resolves to input <row>
```

A row that cannot be canonicalized is skipped, because `merge_manifest` already
reports that row as failed; only an existing container can be overwritten. The
existing checks for the existing pack and the manifest file, and every `Merge`
arm check, are unchanged. The pack format and the merge itself are untouched.

## Tests

The red-first unit test is
`tests::merge_manifest_output_aliasing_a_row_container_is_rejected`
(`crates/riptide-render/src/bin/native_pack.rs:1658-1681`). It builds
`Command::MergeManifest` with `output == the row container`, requires `Err`, and
asserts the container and manifest bytes are unchanged.
`tests::merge_manifest_read_failure_is_not_silently_ignored` (`:1684-1702`)
makes the manifest a directory and requires the `read manifest` error instead of
a skipped scan. The end-to-end test is
`merge_manifest_output_aliasing_a_row_container_is_refused`
(`crates/riptide-render/tests/native_pack.rs:161-198`). It runs the binary twice,
with and without `--allow-partial`, requires exit 2, the `resolves to input`
message, and unchanged container, manifest and existing bytes.

Red first, before the row loop existed:

```powershell
cargo test --locked -p riptide-render --bin native_pack merge_manifest_output_aliasing_a_row_container_is_rejected -- --nocapture
```

```text
running 1 test
thread 'tests::merge_manifest_output_aliasing_a_row_container_is_rejected' (14400) panicked at
called `Result::unwrap_err()` on an `Ok` value: ()
test tests::merge_manifest_output_aliasing_a_row_container_is_rejected ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 31 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-render --bin native_pack`
```

```powershell
cargo test --locked -p riptide-render --test native_pack merge_manifest_output_aliasing_a_row_container_is_refused -- --nocapture
```

```text
running 1 test
thread 'merge_manifest_output_aliasing_a_row_container_is_refused' (5720) panicked at
crates\riptide-render\tests\native_pack.rs:178:5:
[87, 65, 86, 69, 45, 72, 79, 83, 84, ...]
test merge_manifest_output_aliasing_a_row_container_is_refused ... FAILED
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.20s
error: test failed, to rerun pass `-p riptide-render --test native_pack`
```

The byte array is the test's `{:?}` dump of the binary's stderr; it held the
missing-sidecar refusal, not `resolves to input`, so the assertion failed for
the absent alias check. After the fix both tests pass:

```text
test tests::merge_manifest_output_aliasing_a_row_container_is_rejected ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 31 filtered out; finished in 0.01s

test merge_manifest_output_aliasing_a_row_container_is_refused ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.18s
```

The fail-closed read test was added after the first review and watched fail
before the read error was returned:

```text
running 1 test
thread 'tests::merge_manifest_read_failure_is_not_silently_ignored' (17764) panicked at
crates\riptide-render\src\bin\native_pack.rs:1697:53:
called `Result::unwrap_err()` on an `Ok` value: ()
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 32 filtered out; finished in 0.00s
```

## Mutation check

Dropping the new row parse made both alias tests fail with exit 101. The unit
test observed `Ok(())` from `reject_aliases`; the integration test fell through
to the existing missing-sidecar refusal, so its `resolves to input` assertion
failed. The mutation was reverted before the commit; the committed diff holds
the row parse only.

```text
test tests::merge_manifest_output_aliasing_a_row_container_is_rejected ... FAILED
thread 'tests::merge_manifest_output_aliasing_a_row_container_is_rejected' (6732) panicked at
crates\riptide-render\src\bin\native_pack.rs:1655:53:
called `Result::unwrap_err()` on an `Ok` value: ()
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 32 filtered out; finished in 0.00s

test merge_manifest_output_aliasing_a_row_container_is_refused ... FAILED
thread 'merge_manifest_output_aliasing_a_row_container_is_refused' (25292) panicked at
crates\riptide-render\tests\native_pack.rs:188:9:
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 3 filtered out; finished in 0.19s

mutation unit=101 integration=101
```

## Review follow-up

An independent reviewer checked `1380361..7e74477` and found no critical or
important issues. Three minor items were addressed before the final push: the
manifest read now fails closed, the alias unit test also asserts the manifest
bytes, and the integration test also runs with `--allow-partial`. The trailing
blank line in this file was removed.

## Verification

The requested filter matches test names, not target names, so it ran 0 tests;
the binary and integration targets were run explicitly.

```powershell
cargo test --locked -p riptide-render native_pack
cargo test --locked -p riptide-render --bin native_pack
cargo test --locked -p riptide-render --test native_pack
```

```text
native_pack filter: 0 tests matched in every target; all targets exited 0
--bin native_pack: running 33 tests; test result: ok. 33 passed; 0 failed; 0 ignored
--test native_pack: running 4 tests; test result: ok. 4 passed; 0 failed; 0 ignored
```

```powershell
cargo test --locked -p riptide-render 2>&1 | Select-String -Pattern '^test result:'
```

```text
test result: ok. 33 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 33 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.10s
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.21s
test result: ok. 1 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 4 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 3 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 4 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 1 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

All 22 reported suites exit 0; the GPU and window tests stay `ignored`.

```powershell
cargo fmt --all -- --check
cargo clippy --locked -p riptide-render --all-targets -- -D warnings
```

```text
fmt=0 focused=0 clippy=0
```

## Repository checks

The branch was merged with upstream/master `d549c98` (the #1294 shader merge and
dashboard docs) before this run, so the diff against upstream/master holds only
the four files this change lists. The index is regenerated from the new entry,
then checked. The changed-entry gate, payload guard, citation and anchor checks
read the committed diff and tree.

```powershell
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1 -Check -Strict
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Check -Strict
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
python tools/citation-check.py
python tools/anchor-check.py
python tools/payload-guard.py --diff-from upstream/master
```

```text
wrote docs/evidence/INDEX.md (344 entries; 0 missing dates)
docs/evidence/INDEX.md is up to date
checked 344 evidence files in strict mode; 0 missing; allowlist 172 entries, 0 stale
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 172 entries, 0 stale
citation-check: checked 421 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 49 anchor link(s) in 409 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
payload-guard: checked 4 path(s); 0 problem(s)
```
