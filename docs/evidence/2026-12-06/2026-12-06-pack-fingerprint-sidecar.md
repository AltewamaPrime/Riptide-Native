command: cargo test --locked -p riptide-render --bin native_pack
date: 2026-12-06
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); NVIDIA GeForce RTX 5080; no GPU workload and no title launch
result: The #500 merge deleted the sidecar writer and merge check; they are restored so merge_packs, merge_manifest and single_pack write <pack>.fingerprint, a stale or missing merge source is refused by name, a written pack loads as fingerprint=verified, and coverage prints pack-fingerprint=<hex>; writer tests 31 passed and loader tests 7 passed
title: Restore the pack fingerprint sidecar writer and merge check (#1201, claim #1202; #1044, claim #1051)

# Restore the pack fingerprint sidecar writer and merge check (#1201, claim #1202; #1044, claim #1051)

The #500 merge deleted `write_fingerprint_sidecar` and `check_merge_source` from
`crates/riptide-render/src/bin/native_pack.rs`. New packs then loaded as
`fingerprint=unverified`, the coverage gate printed `pack-fingerprint=absent`,
and `--merge` copied entries from a stale source without refusing it. The writer,
the merge-source check and the six sidecar tests are restored on the #500
structure; `--merge-manifest` gained the same check and sidecar write. The sidecar
format and the loader are unchanged.

## Restoration verification

The writer binary tests include the six restored sidecar tests and one new
`merge_manifest` sidecar test:

```powershell
cargo test --locked -p riptide-render --bin native_pack
```

```text
test tests::fingerprint_sidecar_is_one_hex_line_beside_the_pack ... ok
test tests::merge_writes_the_fingerprint_sidecar ... ok
test tests::merge_manifest_writes_the_fingerprint_sidecar ... ok
test tests::merge_refuses_an_existing_pack_without_a_sidecar ... ok
test tests::merge_refuses_a_stale_existing_sidecar ... ok
test tests::merge_refuses_a_malformed_existing_sidecar ... ok
test tests::merge_accepts_a_matching_existing_sidecar ... ok
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The loader suite still verifies the same sidecar bytes:

```powershell
cargo test --locked -p riptide-loader native_pack
```

```text
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 347 filtered out
```

A missing source sidecar is refused before any entry is copied, and a stale one
names both fingerprints:

```powershell
target\debug\native_pack.exe --merge $dir\missing-out.hsh $dir\missing.hsh
target\debug\native_pack.exe --merge $dir\stale-out.hsh $dir\stale.hsh
```

```text
NATIVE-PACK merge refused: existing pack ...\missing.hsh has no fingerprint sidecar; rebuild it with `native_pack <container> <out.hsh> [node_mask] [flags]` before merging
missing_exit=2
NATIVE-PACK merge refused: existing pack ...\stale.hsh was built with fingerprint deadbeef but the current fingerprint is 61643437626238376237383732653162...; rebuild it with `native_pack <container> <out.hsh> [node_mask] [flags]` before merging
stale_exit=2
```

A matching source merge writes the output pack and its sidecar; the sidecar is
1,710 hex characters plus one LF:

```text
NATIVE-PACK fingerprint sidecar=...\matching-out.hsh.fingerprint fp_len=855
NATIVE-PACK merged entries=0 pack=44 path=...\matching-out.hsh
matching_exit=0
sidecar_len=1710
```

An ad-hoc end-to-end probe wrote `merged.hsh` through `merge_packs` with the
loader's host configured, then loaded it through the loader's
`check_fingerprint`/`load_pack` path:

```text
NATIVE-PACK fingerprint sidecar=...\merged.hsh.fingerprint fp_len=855
NATIVE-PACK loaded 44 bytes from ...\merged.hsh fingerprint=verified
```

The coverage gate reads the same file and prints the matching value (it exits 1
because the empty dump has no containers to audit, not because of the sidecar):

```powershell
target\debug\native_pack_coverage.exe --dump $dir\empty-dump $dir\matching-out.hsh
```

```text
fingerprint=61643437626238376237383732653162
pack-fingerprint=61643437626238376237383732653162
empty-audit reason=no containers audited
coverage_exit=1
```

The original landing (#1044, claim #1051) is documented below; its loader and
format sections still describe the unchanged sidecar.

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
the `native_pack` filter. This block is from the original landing; #500 later
moved the two `native_stage` tests to `riptide-pack`, so the current filter runs
7 tests:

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

The writer side is covered by the sidecar format test, the merge source checks
and the `merge_manifest` sidecar test:

```powershell
cargo test --locked -p riptide-render --bin native_pack
```

```text
test tests::fingerprint_sidecar_is_one_hex_line_beside_the_pack ... ok
test tests::merge_writes_the_fingerprint_sidecar ... ok
test tests::merge_manifest_writes_the_fingerprint_sidecar ... ok
test tests::merge_refuses_an_existing_pack_without_a_sidecar ... ok
test tests::merge_refuses_a_stale_existing_sidecar ... ok
test tests::merge_refuses_a_malformed_existing_sidecar ... ok
test tests::merge_accepts_a_matching_existing_sidecar ... ok
test result: ok. 31 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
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

From the original #1044 landing (pre-#500):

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

Those were the four scoped paths of the original #1044 landing. The #1201
restoration changes only `crates/riptide-render/src/bin/native_pack.rs`, this
entry and `docs/evidence/INDEX.md`; the loader is untouched.
