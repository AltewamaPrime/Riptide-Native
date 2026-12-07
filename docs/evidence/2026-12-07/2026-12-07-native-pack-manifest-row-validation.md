command: cargo test --locked -p riptide-render
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: A malformed native_pack manifest row fails by name with its 1-based line number before an output pack is written; valid 3/4-column rows and the #735 fail-closed accounting are unchanged, and the crate suite, fmt, clippy and repository checks pass
title: Reject a malformed native_pack manifest row instead of skipping it (#831, claim #1328)

# Reject a malformed native_pack manifest row instead of skipping it (#831, claim #1328)

`manifest_row` returned `Option` and `merge_manifest` turned every `None` into
`continue`, so a row with `notanumber` in the node-mask column, a non-numeric
flag, or two/five columns was dropped while the summary still reported
`failed=0` and wrote a smaller pack. The parser is now fallible, and the whole
manifest is parsed before the merge loop, so the error is named with its 1-based
line number.

## Change

`ManifestRow` (`crates/riptide-render/src/bin/native_pack.rs:848-855`) carries
the input, node mask, flags, expected key and line. `manifest_row`
(`:860-914`) returns `Result<Option<ManifestRow>, String>`: a blank line, a `#`
comment (including an indented one), and the documented
`container` / `node_mask` / `pso_flags` header (including a UTF-8 BOM) are
`Ok(None)`; a bad column count, node mask or flag is
`Err("manifest line N: ...")`. The header is matched by its labels rather than
the bare word `container`, because a data row may name a file `container` (the
issue's own `container\tnotanumber\t0` example).

`parse_manifest` (`:916-924`) parses every line before `merge_manifest`
(`:1064`) reaches the merge loop. A parse error prints the named error and
returns exit 1 before `builder.build` and the output write (`:1119-1126`).
`reject_aliases` uses the same parser (`:559-562`), so the CLI reports the
named error at exit 2 before reading the existing pack or any row container.

`MergeCounts`, `merge_exit`, `--allow-partial` and the #735 accounting are
unchanged. A malformed row is a usage error, not a `RowResult`, so
`--allow-partial` does not rescue it.

## Tests

The red-first merge test is
`tests::merge_manifest_rejects_a_malformed_row_before_writing`
(`crates/riptide-render/src/bin/native_pack.rs:1888`). Before the change it
observed the old behaviour: exit 0, `failed=0`, and a 44-byte output pack:

```powershell
cargo test --locked -p riptide-render --bin native_pack merge_manifest_rejects_a_malformed_row_before_writing -- --nocapture
```

```text
NATIVE-PACK manifest merged=0 failed=0 mismatch=0 duplicate=0 pack=44 path=<temp>\merged.hsh
NATIVE-PACK fingerprint sidecar=<temp>\merged.hsh.fingerprint fp_len=855
thread 'tests::merge_manifest_rejects_a_malformed_row_before_writing' panicked at
assertion `left == right` failed: allow_partial=false: a malformed row is not a row failure
  left: ExitCode(ExitCode(0))
 right: ExitCode(ExitCode(1))
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 33 filtered out; finished in 0.02s
```

The end-to-end red test is
`merge_manifest_rejects_a_malformed_row_with_its_line_before_writing`
(`crates/riptide-render/tests/native_pack.rs:201`). Before the change the
malformed row was skipped and the run fell through to the unrelated
missing-sidecar refusal instead of naming the row. After the change the test
requires the `NATIVE-PACK manifest line 2:` message and no output pack or
`.fingerprint` sidecar:

```powershell
cargo test --locked -p riptide-render --test native_pack merge_manifest_rejects_a_malformed_row_with_its_line_before_writing -- --nocapture
```

```text
thread 'merge_manifest_rejects_a_malformed_row_with_its_line_before_writing' panicked at
crates\riptide-render\tests\native_pack.rs:226:9:
bad-node-mask: NATIVE-PACK merge refused: existing pack <temp>\existing.hsh has no
fingerprint sidecar; rebuild it with `native_pack <container> <out.hsh> [node_mask] [flags]` before merging
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out; finished in 0.19s
```

The parser tests were added before `ManifestRow`/`parse_manifest` existed and
failed to compile (`E0432: unresolved imports super::ManifestRow,
super::parse_manifest`). They cover valid three- and four-column rows, a valid
row whose container path is literally `container`, a BOM-prefixed header, an
indented comment, a non-numeric node mask, a non-numeric flag, a two-column row
and a five-column row. The CLI run below shows the acceptance shape directly:

```powershell
native_pack.exe --merge-manifest <temp>\out.hsh <temp>\existing.hsh <temp>\manifest.tsv
# manifest.tsv: container<TAB>node_mask<TAB>pso_flags<TAB>expected-key
#               container<TAB>notanumber<TAB>0
```

```text
NATIVE-PACK manifest line 2: node mask "notanumber" is not a number
exit=2
out_exists=False
```

After the change the focused tests pass:

```powershell
cargo test --locked -p riptide-render --bin native_pack
cargo test --locked -p riptide-render --test native_pack
```

```text
running 39 tests
test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
running 5 tests
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
```

## Test sensitivity

The BOM and indentation handling added for the review is not assumed. Removing
the BOM strip made the parser test fail with
`manifest line 3: node mask "node_mask" is not a number`; removing `trim_start`
made it fail with `manifest line 1: expected 3 or 4 tab-separated columns,
found 1`. Both mutations were reverted before the commit.

## Verification

The full crate suite exits 0. The 22 `test result:` lines below are the complete
set; the GPU and window tests stay `ignored` as before.

```powershell
cargo test --locked -p riptide-render
```

```text
test result: ok. 33 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 39 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.18s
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
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
test result: ok. 1 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

```powershell
cargo fmt --all -- --check
cargo clippy --locked -p riptide-render --all-targets -- -D warnings
```

```text
fmt=0
clippy=0
```

## Review follow-up

An independent reviewer checked `1f5a98d..6680b07` and found no critical or
important issues. The four minor items were addressed before the push: BOM and
indented header/comment recognition with the sensitivity check above, a valid
`container\t0\t0` row in the parser test, the help text now says a parsed row
that "failed or mismatched" is what `--allow-partial` rescues, and the CLI test
asserts no `.fingerprint` sidecar. The reviewer rechecked the final tree and
confirmed all four, with no new issues.

## Repository checks

The index is regenerated from the new entry, then checked. The changed-entry
gate, payload guard, citation and anchor checks read the committed diff and
tree.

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
wrote docs/evidence/INDEX.md (352 entries; 0 missing dates)
docs/evidence/INDEX.md is up to date
checked 352 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
citation-check: checked 444 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 50 anchor link(s) in 418 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
payload-guard: checked 4 path(s); 0 problem(s)
```
