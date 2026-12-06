command: cargo test --locked -p riptide-loader native_pack
date: 2026-12-06
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); NVIDIA GeForce RTX 5080; no GPU workload and no title launch
result: native_pack writes <pack>.fingerprint as one hex line and refuses to merge an existing pack whose sidecar is missing, stale or malformed; the loader verifies the sidecar, refuses a stale or malformed one with one named line, and loads a missing one as unverified; loader tests 9 passed, writer tests 24 passed, workspace tests, fmt and clippy exit 0
title: Refuse a pack with a stale translator fingerprint (#1044, claim #1051)

# Refuse a pack with a stale translator fingerprint (#1044, claim #1051)

The pack key joins the translator fingerprint (`crates/riptide-render/src/roots.rs:17-23`,
`crates/riptide-pack/src/lib.rs:113-127`), so a translator change leaves every
entry unreachable without changing the pack file. Run 509 matched 0 of 6,496
keys and produced 0 draws. The pack now carries the fingerprint it was built
with, and the loader refuses it by name when the running translator differs.

## Sidecar format

`native_pack` writes `<pack>.fingerprint` beside the pack after writing the
pack itself. The file is one line: the full
`riptide_shader::emit::translation_fingerprint()` bytes as lowercase hex,
followed by one LF. The extension is kept, so `merged.hsh` gets
`merged.hsh.fingerprint`.

The current debug profile is 855 fingerprint bytes, so the sidecar is 1,710
hex characters plus the newline (1,711 bytes). The writer test
`merge_writes_the_fingerprint_sidecar` writes a matching sidecar for an empty
existing pack, calls `merge_packs`, and asserts the output sidecar equals the
current fingerprint. A stale sidecar captured before the rebase was still one
line of 1,711 bytes:

```text
sidecar_len=1711 lines=1 lf_end=True
```

`crates/riptide-render/src/bin/native_pack.rs` calls
`write_fingerprint_sidecar` from both the single-pack and merge write paths.

## Merge refuses an unverified existing pack

`--merge` copies the existing entries under their old keys. It must not stamp
them with the current fingerprint unless the existing pack was built with it,
or the output sidecar would launder stale entries as `verified`. Before it
copies anything, `check_merge_source` reads `<existing>.fingerprint` and refuses
a missing, stale, malformed or unreadable one.

A real CLI run on an empty pack with no sidecar:

```powershell
target\debug\native_pack.exe --merge "$dir\refused.hsh" "$dir\existing.hsh"
```

```text
NATIVE-PACK merge refused: existing pack ...\existing.hsh has no fingerprint sidecar; rebuild it with `native_pack <container> <out.hsh> [node_mask] [flags]` before merging
refused_exit=2
```

A pack with a stale sidecar from before the rebase is refused by name. The
current fingerprint value is elided for width; the test asserts the full
values:

```text
NATIVE-PACK merge refused: existing pack ...\existing2.hsh was built with fingerprint 6561303230393138... but the current fingerprint is 3234316531383566...; rebuild it with `native_pack <container> <out.hsh> [node_mask] [flags]` before merging
stale_exit=2
```

## Loader behavior and the mismatch line

`load_pack` in `crates/riptide-loader/src/hle/native_pack.rs` reads the sidecar
before parsing the pack:

- matching sidecar: the pack loads and the existing loaded line gains
  `fingerprint=verified`;
- missing sidecar: the pack loads as before with `fingerprint=unverified`;
- stale, empty, malformed or unreadable sidecar: the pack does not load and one
  named line is printed.

The stale line is produced by `stale_fingerprint_line`; this test pins the
whole shape with short values:

```rust
assert_eq!(
    stale_fingerprint_line(
        std::path::Path::new("pack.hsh"),
        std::path::Path::new("pack.hsh.fingerprint"),
        &built,
        &[0xbe, 0xef],
    ),
    "NATIVE-PACK STALE FINGERPRINT pack=pack.hsh sidecar=pack.hsh.fingerprint \
     built=deadbeef current=beef; rebuild with \
     `native_pack <container> <out.hsh> [node_mask] [flags]`"
);
```

```text
NATIVE-PACK STALE FINGERPRINT pack=pack.hsh sidecar=pack.hsh.fingerprint built=deadbeef current=beef; rebuild with `native_pack <container> <out.hsh> [node_mask] [flags]`
```

The real mismatch test writes `built=deadbeef`, computes the full current
fingerprint and asserts the error contains both values and the rebuild command:

```rust
assert!(error.starts_with("NATIVE-PACK STALE FINGERPRINT "), "{error}");
assert!(error.contains(&format!("built={}", hex(&built))), "{error}");
assert!(error.contains(&format!("current={}", hex(&current))), "{error}");
assert!(
    error.contains("rebuild with `native_pack <container> <out.hsh> [node_mask] [flags]`"),
    "{error}"
);
assert!(load_pack(&path).is_none());
```

The real line names the full 1,710-hex current value; it is elided here only
for width. The captured `--nocapture` run begins:

```text
NATIVE-PACK STALE FINGERPRINT pack=C:\Users\Usuario\AppData\Local\Temp\riptide-native-pack-58096-mismatch.hsh sidecar=C:\Users\Usuario\AppData\Local\Temp\riptide-native-pack-58096-mismatch.hsh.fingerprint built=deadbeef current=6561303230393138...
```

Empty and malformed sidecars are named failures, not silent passes:

```text
NATIVE-PACK sidecar ...\empty-sidecar.hsh.fingerprint is empty; refusing pack ...\empty-sidecar.hsh
NATIVE-PACK sidecar ...\malformed-sidecar.hsh.fingerprint contains a non-hex character; refusing pack ...\malformed-sidecar.hsh
```

## Tests

The three required loader cases and the two malformed-sidecar cases run under
the `native_pack` filter:

```powershell
cargo test --locked -p riptide-loader native_pack
```

```text
running 9 tests
test hle::native_pack::tests::native_stage_rejects_empty_and_malformed_containers ... ok
test hle::native_pack::tests::native_stage_rejects_a_container_without_dxil_or_accc ... ok
test hle::native_pack::tests::translated_names_a_missing_stage ... ok
test hle::native_pack::tests::translated_reports_an_unset_pack_for_a_stage_container ... ok
test hle::native_pack::tests::missing_sidecar_loads_as_unverified ... ok
test hle::native_pack::tests::malformed_sidecar_is_a_named_failure ... ok
test hle::native_pack::tests::empty_sidecar_is_a_named_failure ... ok
test hle::native_pack::tests::mismatched_sidecar_refuses_and_names_both_fingerprints ... ok
test hle::native_pack::tests::matching_sidecar_loads_the_pack ... ok

test result: ok. 9 passed; 0 failed; 0 ignored; 0 measured; 253 filtered out; finished in 0.00s
loader_exit=0
```

The writer side is covered by the sidecar format test and the merge source
checks:

```powershell
cargo test --locked -p riptide-render --bin native_pack
```

```text
test tests::fingerprint_sidecar_is_one_hex_line_beside_the_pack ... ok
test tests::merge_writes_the_fingerprint_sidecar ... ok
test tests::merge_refuses_an_existing_pack_without_a_sidecar ... ok
test tests::merge_refuses_a_stale_existing_sidecar ... ok
test tests::merge_refuses_a_malformed_existing_sidecar ... ok
test tests::merge_accepts_a_matching_existing_sidecar ... ok
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
writer_bin_exit=0
```

```powershell
cargo test --locked -p riptide-render --test native_pack
```

```text
running 3 tests
test single_input_output_alias_is_refused_before_reading ... ok
test merge_output_aliasing_existing_or_container_is_refused ... ok
test a_synthetic_one_entry_pack_reports_match_and_mismatch ... ok

test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
integration_exit=0
```

## Gates

```text
cargo test --locked --workspace
  all suites and doctests pass; workspace_test_exit=0

cargo fmt --all -- --check
  fmt_exit=0

cargo clippy --locked --workspace --all-targets -- -D warnings
  clippy_exit=0
```

No pack-format or key-derivation file changed. The only Rust changes are
`crates/riptide-render/src/bin/native_pack.rs` and
`crates/riptide-loader/src/hle/native_pack.rs`; `crates/riptide-pack/src/lib.rs`
and `crates/riptide-render/src/roots.rs` are untouched. There is no automatic
rebuild.

```powershell
git diff --name-only upstream/master...HEAD
```

```text
crates/riptide-loader/src/hle/native_pack.rs
crates/riptide-render/src/bin/native_pack.rs
docs/evidence/2026-12-06/2026-12-06-pack-fingerprint-sidecar.md
docs/evidence/INDEX.md
```

Those are exactly the four scoped paths.
