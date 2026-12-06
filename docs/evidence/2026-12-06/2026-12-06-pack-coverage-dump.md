command: cargo test --locked -p riptide-render --bin native_pack_coverage
date: 2026-12-06
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: native_pack_coverage reads <blake3[:16]>.bin containers and legacy stream pairs, reports per-stage distinct/present/missing with the first three missing keys, derives compute keys at node mask 1, exits 1 on a miss or an empty audit, prints the translator fingerprint in the header and exits 2 before auditing on an --expect-fingerprint mismatch; 14 synthetic tests pass, fmt, clippy and docs are clean
title: Read the current shader dump and require its translator fingerprint in native_pack_coverage (#1093, claim #1095; #1115, claim #1117)

# Read the current shader dump and require its translator fingerprint in native_pack_coverage (#1093, claim #1095; #1115, claim #1117)

`RIPTIDE_SHADER_DUMP` writes one console container per submitted shader as
`<blake3[:16]>.bin` (`crates/riptide-loader/src/hle/d3d12_xs.rs:2972-2975`). The
coverage tool only read legacy `<id>-stream.txt` plus `<id>-vertex.bin` and
`<id>-pixel.bin` pairs, so Run 519's key check was done by hand from
`SHADER-GRAPHICS ... key=` lines. This change makes the tool read both shapes.

Follow-up #1115 (claim #1117) makes the build identity explicit: the header
prints the translator fingerprint and `--expect-fingerprint` refuses a dump
taken by another build before any key is audited.

Follow-up #1103 (claim #1104) closes the remaining gate holes: an audit with
zero distinct containers now prints `empty-audit reason=no containers audited`
and exits 1, legacy streams audit CS and MS containers as well as VS/PS, and
legacy keys use `key_node_mask(stage, node_mask)` so compute uses mask 1 at the
default.

## Both dump shapes

`--dump <dir>` and a positional directory scan the same directory:

- a `<hash>.bin` file is a hook container when its stem is exactly 16 ASCII hex
  digits and its extension is `.bin` (`crates/riptide-render/src/bin/native_pack_coverage.rs:168-177`);
- an `<id>-stream.txt` file is legacy when its stem before `-stream.txt` is all
  digits (`crates/riptide-render/src/bin/native_pack_coverage.rs:163-166`).

A single `<hash>.bin` or `<id>-stream.txt` path also works. If both shapes are
present, both are audited. A legacy stream still names its sibling container
files; a missing sibling is reported as `missing-input`. The legacy reader
audits vertex, pixel, compute and mesh pairs, so `<id>-compute.bin` uses the
same compute node mask 1 default as the current hook.

## Stage and key

For a hook container, `native_stage` parses the `DXIL` or `ACCC` part and reads
the first vertex, pixel, compute or mesh program
(`crates/riptide-render/src/bin/native_pack_coverage.rs:438-450`). This mirrors
the loader's private reader. A legacy pair takes its stage from the stream's
`stage=vertex`/`stage=pixel` row with a nonzero `bytes=` value, as before.

The key is `native_pack_key(stage, container, node_mask, flags)`, so it includes
the translator fingerprint (`crates/riptide-render/src/roots.rs:38-50`).
`--node-mask` and `--flags` accept decimal or `0x` hex and default to 0. A
requested mask of 0 becomes 1 for compute, matching the #1066 writer rule; an
explicit nonzero mask is preserved, and graphics keep 0
(`crates/riptide-render/src/bin/native_pack_coverage.rs:267-273`).

## Translator fingerprint

`riptide_shader::emit::translation_fingerprint()` covers the translator source
hash, profile and features, every `VICTORY_*` switch and the host wave, heap and
view facts. The header prints its first 16 bytes as lowercase hex immediately
after the node-mask line, using the same `take(16)` shape as the loader's
`RIPTIDE_KEY_LOG` value
(`crates/riptide-loader/src/hle/native_pack.rs:176-180`):

```text
Keys use this build and its translation settings (node mask=0 [compute 1], flags=0).
fingerprint=64353539623661393363616664383461
```

`--expect-fingerprint <hex>` accepts the full fingerprint or its 16-byte
truncated form, in upper or lower case. A 16-byte value is compared with
`current[..16]`; a longer value is compared with the whole current fingerprint.
A mismatch writes one `fingerprint-mismatch expected=... current=...` line with
the 16-byte prefixes and exits 2 from `run_with` before `dump_inputs` or
`PackReader::open` runs, so no `present`, `missing`, `per-stage` or `totals`
line is produced. A shorter, odd-length or non-hex value is a usage error and
also exits 2. Omitting the flag changes nothing except the new header line.

The real CLI confirms both paths without reading the dump or pack, since these
paths do not exist:

```powershell
target\debug\native_pack_coverage.exe --expect-fingerprint 00000000000000000000000000000000 missing-dump missing.hsh
target\debug\native_pack_coverage.exe --expect-fingerprint zz missing-dump missing.hsh
```

```text
fingerprint-mismatch expected=00000000000000000000000000000000 current=64353539623661393363616664383461
mismatch_exit=2
native_pack_coverage: --expect-fingerprint needs a full or 16-byte hex fingerprint
malformed_exit=2
```

## Report and exit code

Containers are deduplicated by stage and container bytes. One line per distinct
container names its source, stage, key and effective mask. The per-stage summary
ends with up to the first three missing keys for that stage:

```text
Coverage is limited to the supplied dump containers.
Keys use this build and its translation settings (node mask=0 [compute 1], flags=0).
fingerprint=64353539623661393363616664383461
present file=0000000000000001.bin stage=CS key=b7a319180d5c14194969ae596be05197dc0d7df572620faa66383e65c24b46c3 mask=1
missing file=0000000000000002.bin stage=CS key=196610ebb53b4bc20847f3060e5e7c80b1dd2d148af7ec7d7fe1f36b3537b092 mask=1
missing file=0000000000000003.bin stage=CS key=9416bf836217731f561ab252ef7adab4362d94484cb0d83187f4162b6fe033a8 mask=1
missing file=0000000000000004.bin stage=CS key=a90ded21769c635c945a19347aa6d57f719fc3c6e056b6cbe661ae04a82c97da mask=1
missing file=0000000000000005.bin stage=CS key=4ca20061adad49cc3d121106669e6215512dc08cd24e021fbfcff2ad11e70cc3 mask=1
unknown-stage file=ffffffffffffffff.bin reason=no vertex, pixel, compute or mesh program
per-stage stage=CS distinct=5 present=1 missing=4 first-missing=196610ebb53b4bc20847f3060e5e7c80b1dd2d148af7ec7d7fe1f36b3537b092,9416bf836217731f561ab252ef7adab4362d94484cb0d83187f4162b6fe033a8,a90ded21769c635c945a19347aa6d57f719fc3c6e056b6cbe661ae04a82c97da
totals distinct=6 present=1 missing=4 unknown-stage=1 missing-input=0
```

The exit status is 0 only when at least one container was audited and every
audited key is present. It is 1 when no container was audited, a key is
missing, a container has no known stage, or a legacy stream names an absent
container, so a rebuild gate fails on incomplete coverage. An empty dump
directory and an audit with zero distinct containers print `empty-audit
reason=no containers audited` before the totals and exit 1. It is 2 for
malformed arguments or a mismatched `--expect-fingerprint`; the mismatch is
checked before the dump is read, so that run prints only the named line. The
tests below call the same `run_with` entry point as `main`; the missing case
asserts exit 1 and the fully covered test asserts exit 0.

## Synthetic tests

No title, game data, GPU or network is used. The tests create temporary
directories and build containers from bytes:

- `dump_containers_report_per_stage_hits_misses_and_gate` builds FSPX/ACCC
  compute containers, puts one key in a small pack, adds four distinct missing
  containers, a duplicate container under a second name and one unknown-stage
  file, then checks the per-stage counts, the first three missing keys,
  deduplication, the unknown-stage row and exit 1.
- `a_fully_covered_dump_exits_success` puts the only container's key in the pack
  and checks exit 0.
- `legacy_stream_pairs_still_audit` keeps the old stream text shape, checks the
  VS hit, PS miss, absent PS and compute containers, checks exit 1 through
  `--dump`, and checks a single legacy stream path.
- `legacy_compute_uses_the_console_node_mask` gives a legacy stream one
  `<id>-compute.bin`, stores its key at mask 1 and checks the default audit
  finds it and exits 0.
- `legacy_mesh_uses_the_graphics_node_mask` gives a legacy stream one
  `<id>-mesh.bin`, stores its key at mask 0 and checks the default audit finds
  it and exits 0.
- `a_stream_without_an_audited_container_fails_the_gate` keeps only an
  unsupported legacy stage, checks the `empty-audit reason=no containers
  audited` line and `totals distinct=0`, and checks exit 1 so an empty audit
  cannot pass a rebuild gate.
- `an_empty_dump_directory_fails_with_a_named_reason` audits a directory with
  no dump files, checks the same named reason and exit 1 through `--dump`, so a
  wrong path cannot report green.
- `an_unknown_stage_alone_fails_the_gate` puts one unparseable container in an
  otherwise empty pack and checks the unknown-stage row and exit 1.
- `explicit_node_mask_and_flags_select_the_pack_key` stores a compute key at
  `(5, 9)` and checks that `--node-mask 5 --flags 9` finds it.
- `dump_and_key_options_parse` covers `--dump`, `--node-mask`, `--flags`, the
  legacy positional form and exit 2 for malformed arguments.
- `header_carries_the_translation_fingerprint` audits a present synthetic
  container and checks the header line equals the first 16 bytes of
  `translation_fingerprint()` and comes before the first `present` row.
- `matching_expected_fingerprint_audits` passes the truncated lowercase, full
  lowercase and truncated uppercase values and checks each audits the container
  and exits 0.
- `a_different_expected_fingerprint_exits_two_without_auditing` passes a
  differing 16-byte value against a valid dump and pack, checks the single
  `fingerprint-mismatch expected=... current=...` line, exit 2 and no `present`,
  `missing` or header rows.
- `malformed_expected_fingerprint_is_a_usage_error` passes non-hex, short, odd
  and 30-hex-digit values and checks `parse_args` rejects them and the CLI exits
  2.

```text
running 14 tests
test tests::dump_and_key_options_parse ... ok
test tests::malformed_expected_fingerprint_is_a_usage_error ... ok
test tests::a_different_expected_fingerprint_exits_two_without_auditing ... ok
test tests::a_fully_covered_dump_exits_success ... ok
test tests::explicit_node_mask_and_flags_select_the_pack_key ... ok
test tests::header_carries_the_translation_fingerprint ... ok
test tests::matching_expected_fingerprint_audits ... ok
test tests::a_stream_without_an_audited_container_fails_the_gate ... ok
test tests::an_empty_dump_directory_fails_with_a_named_reason ... ok
test tests::legacy_compute_uses_the_console_node_mask ... ok
test tests::an_unknown_stage_alone_fails_the_gate ... ok
test tests::legacy_mesh_uses_the_graphics_node_mask ... ok
test tests::legacy_stream_pairs_still_audit ... ok
test tests::dump_containers_report_per_stage_hits_misses_and_gate ... ok
test result: ok. 14 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo fmt --all -- --check` exits 0. `cargo clippy --locked -p riptide-render
--all-targets -- -D warnings` exits 0. `RUSTDOCFLAGS=-D warnings cargo doc
--locked --workspace --no-deps` exits 0.

The first CI run failed its `Check the docs` step with exit 101 because the new
module-level usage lines held unescaped angle brackets (`<dir>`, `<id>`,
`<hash>`). Rustdoc read them as HTML tags:

```text
error: unclosed HTML tag `dir`
 --> crates/riptide-render/src/bin/native_pack_coverage.rs:4:35
error: unclosed HTML tag `id`
 --> crates/riptide-render/src/bin/native_pack_coverage.rs:5:38
error: unclosed HTML tag `hash`
 --> crates/riptide-render/src/bin/native_pack_coverage.rs:5:54
```

The usage lines are now wrapped in backticks, and the exact workspace doc gate
passes locally. The two advisory claim checks in the same job also exited 1
with `continue-on-error: true`; they are not the failing step and are left
untouched.

## Scope

The pack format, key derivation, roots module, `native_pack` writer and glossary
are unchanged. Only the coverage reader, its inline tests, this entry and the
generated evidence index are touched. The audit rows are unchanged; the header
gains the `fingerprint=` line and `--expect-fingerprint` adds the pre-audit
gate.
