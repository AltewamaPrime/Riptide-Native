command: cargo test --locked -p riptide-render
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: A repeated --node-mask or --flags is a named usage error with exit 2 instead of silently keeping the last value; the new assertions fail when last-wins is restored, all 27 native_pack_coverage tests and the full riptide-render suite pass, and fmt, clippy, evidence, citation, anchor and payload checks are clean
title: Reject repeated --node-mask and --flags in native_pack_coverage (#1237, claim #1286)

# Reject repeated --node-mask and --flags in native_pack_coverage (#1237, claim #1286)

`native_pack_coverage` derives a pack key from the requested node mask and flags
for every audited container. `parse_args` rejected a repeated `--dump`
(`crates/riptide-render/src/bin/native_pack_coverage.rs:164-169`) but assigned
`--node-mask` and `--flags` unconditionally, so a second occurrence silently
won. The audit then keyed every container under the last value, which is the
mis-key reported in #1237.

## Change

`parse_args` keeps both values as `Option<u32>` and applies the same
`replace(...).is_some()` check as `--dump`
(`crates/riptide-render/src/bin/native_pack_coverage.rs:155-190`). The first
occurrence stores the parsed decimal or `0x` hex value; the second returns:

```text
--node-mask was given twice
--flags was given twice
```

`run_with_fingerprint` prints `native_pack_coverage: <error>` and exits 2, the
existing usage path, before any dump or pack read. Omitting either option still
yields the default 0 through `unwrap_or(0)`
(`crates/riptide-render/src/bin/native_pack_coverage.rs:212-219`), and valid
single use is unchanged.

## CLI

The built binary reports the named error for all three repeated options and
exits 2. The paths `dumps` and `pack.hsh` do not exist; argument parsing fails
first, so neither is read.

```powershell
cmd /c "target\debug\native_pack_coverage.exe --node-mask 1 --node-mask 2 dumps pack.hsh 2>&1"
cmd /c "target\debug\native_pack_coverage.exe --flags 1 --flags 2 dumps pack.hsh 2>&1"
cmd /c "target\debug\native_pack_coverage.exe --dump a --dump b pack.hsh 2>&1"
```

```text
WAVE-HOST vendor=0x10de wave_max=32
native_pack_coverage: --node-mask was given twice
node_mask_exit=2
WAVE-HOST vendor=0x10de wave_max=32
native_pack_coverage: --flags was given twice
flags_exit=2
WAVE-HOST vendor=0x10de wave_max=32
native_pack_coverage: --dump was given twice
dump_exit=2
```

`WAVE-HOST` is the existing host-profile line on stderr; it is unchanged.

## Tests

`dump_and_key_options_parse` gains one loop after the existing malformed cases
(`crates/riptide-render/src/bin/native_pack_coverage.rs:2129-2151`):

```rust
for (repeated, expected) in [
    (
        &["--node-mask", "1", "--node-mask", "2", "dumps", "pack.hsh"][..],
        "--node-mask was given twice",
    ),
    (
        &["--flags", "1", "--flags", "2", "dumps", "pack.hsh"][..],
        "--flags was given twice",
    ),
] {
    assert_eq!(
        parse_args(
            repeated
                .iter()
                .map(OsString::from)
                .collect::<Vec<_>>()
                .into_iter(),
            full_len,
        ),
        Err(expected.to_owned())
    );
}
```

The existing single-use, positional, malformed and exit-2 assertions are
unchanged.

```powershell
cargo test --locked -p riptide-render --bin native_pack_coverage 2>&1 | Select-String -Pattern '^(running |test tests::dump_and_key_options_parse |test result:)'
```

```text
running 27 tests
test tests::dump_and_key_options_parse ... ok
test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
```

## Mutation check

Restoring the previous last-wins assignments (`node_mask = Some(parsed)` and
`flags = Some(parsed)`) made the same test fail. Each duplicate was isolated so
both assertions were observed:

```text
# last-wins for both
thread 'tests::dump_and_key_options_parse' panicked at crates\riptide-render\src\bin\native_pack_coverage.rs:2136:13:
assertion `left == right` failed
  left: Ok(Options { dump: "dumps", pack: "pack.hsh", node_mask: 2, flags: 0, expect_fingerprint: None })
 right: Err("--node-mask was given twice")

# last-wins for --flags only, --node-mask guard restored
thread 'tests::dump_and_key_options_parse' panicked at crates\riptide-render\src\bin\native_pack_coverage.rs:2138:13:
assertion `left == right` failed
  left: Ok(Options { dump: "dumps", pack: "pack.hsh", node_mask: 0, flags: 2, expect_fingerprint: None })
 right: Err("--flags was given twice")
```

The mutation was reverted before the commit; the committed diff contains the
guarded code only. Both assertions therefore fail under the old behavior and
pass under the fix.

## Verification

```powershell
cargo test --locked -p riptide-render 2>&1 | Select-String -Pattern '^test result:'
```

```text
test result: ok. 33 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.02s
test result: ok. 27 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.19s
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
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.08s
test result: ok. 1 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 19 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

All 22 reported suites exit 0, including 27 native_pack_coverage tests. GPU and
window tests remain `ignored` as before.

```powershell
cargo fmt --all -- --check
cargo clippy --locked -p riptide-render --all-targets -- -D warnings
```

```text
fmt: exit 0, no output
clippy: Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.08s; exit 0
```

## Repository checks

The index is regenerated from the new entry, then checked, and the documentation
checks scan the working tree:

```powershell
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1 -Check -Strict
python tools/citation-check.py
python tools/anchor-check.py
```

```text
wrote docs/evidence/INDEX.md (341 entries; 0 missing dates)
docs/evidence/INDEX.md is up to date
citation-check: checked 418 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 47 anchor link(s) in 406 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
```

The branch was rebased on upstream/master `3f5642c`, which added the #1280
IA-fallback evidence entry, so the regenerated index holds both entries (341
total) and the anchor check scans 406 files.

The changed-entry gate and the payload guard inspect the committed diff. Their
commands and outputs are below.

```powershell
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
python tools/payload-guard.py --diff-from upstream/master
```

```text
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 172 entries, 0 stale
payload-guard: checked 3 path(s); 0 problem(s)
```

The payload guard sees the Rust file, the generated index and the new evidence
file and reports no blocked extension, oversized file or renamed blob.
