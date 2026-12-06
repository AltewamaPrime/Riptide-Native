command: cargo test --locked -p riptide-render --bin native_pack_coverage
date: 2026-12-06
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); only the default adapter vendor is read, with no GPU workload and no title launch
result: native_pack_coverage configures the default host before the fingerprint and keys, accepts the full 855-byte sidecar fingerprint on this NVIDIA host, decodes a sidecar of any non-empty even-length hex exactly as the loader does and prints both full values on a mismatch of any length, rejects an --expect-fingerprint value that is not 16 bytes or the full fingerprint, reads <blake3[:16]>.bin containers and legacy stream pairs, reports per-stage distinct/present/missing with the first three missing keys, derives compute keys at node mask 1, exits 1 on a miss or an empty audit, and exits 2 before auditing on an --expect-fingerprint or pack sidecar mismatch; it prints the 16-byte current and sidecar prefixes in the header, reports an absent sidecar, and exits 2 when the sidecar is malformed, odd, empty or unreadable; 23 synthetic tests pass, fmt, clippy and docs are clean
title: Read the current shader dump, configure the host, require its translator fingerprint and read the pack sidecar in native_pack_coverage (#1093, claim #1095; #1115, claim #1117; #1124, claim #1126; #1127, claim #1133; #1137, claim #1138)

# Read the current shader dump, configure the host, require its translator fingerprint and read the pack sidecar in native_pack_coverage (#1093, claim #1095; #1115, claim #1117; #1124, claim #1126; #1127, claim #1133; #1137, claim #1138)

`RIPTIDE_SHADER_DUMP` writes one console container per submitted shader as
`<blake3[:16]>.bin` (`crates/riptide-loader/src/hle/d3d12_xs.rs:2972-2975`). The
coverage tool only read legacy `<id>-stream.txt` plus `<id>-vertex.bin` and
`<id>-pixel.bin` pairs, so Run 519's key check was done by hand from
`SHADER-GRAPHICS ... key=` lines. This change makes the tool read both shapes.

Follow-up #1115 (claim #1117) makes the build identity explicit: the header
prints the translator fingerprint and `--expect-fingerprint` refuses a dump
taken by another build before any key is audited.

Follow-up #1124 (claim #1126) makes the fingerprint and keys match a configured
host: the tool calls `riptide_render::host::configure_default()` before it
computes either, prints the same no-adapter warning as `native_pack`, accepts
the full sidecar fingerprint, reports full values when a full value differs,
and rejects every `--expect-fingerprint` hex length other than 16 bytes or the
full fingerprint.

Follow-up #1127 (claim #1133) reads the pack's own build identity: when
`<pack>.fingerprint` is present the header prints `pack-fingerprint=...`, and a
sidecar that differs from the running translator exits 2 before the audit, as
the loader does. An older pack without a sidecar prints `pack-fingerprint=absent`
and still audits.

Follow-up #1137 (claim #1138) widens the sidecar decoder to the loader's rule:
any non-empty even-length hex is valid, whatever its byte length. A decoded
sidecar is compared with the current fingerprint byte for byte, so a 16-byte
prefix is decoded but not accepted when the current fingerprint is longer, just
as the loader refuses it. A mismatch of any length prints both full values; the
header keeps the 16-byte prefixes. The `--expect-fingerprint` gate keeps its
16-byte-prefix acceptance.

Follow-up #1103 (claim #1104) closes the remaining gate holes: an audit with
zero distinct containers now prints `empty-audit reason=no containers audited`
and exits 1, legacy streams audit CS and MS containers as well as VS/PS, and
legacy keys use `key_node_mask(stage, node_mask)` so compute uses mask 1 at the
default.

## Both dump shapes

`--dump <dir>` and a positional directory scan the same directory:

- a `<hash>.bin` file is a hook container when its stem is exactly 16 ASCII hex
  digits and its extension is `.bin` (`crates/riptide-render/src/bin/native_pack_coverage.rs:218-227`);
- an `<id>-stream.txt` file is legacy when its stem before `-stream.txt` is all
  digits (`crates/riptide-render/src/bin/native_pack_coverage.rs:213-216`).

A single `<hash>.bin` or `<id>-stream.txt` path also works. If both shapes are
present, both are audited. A legacy stream still names its sibling container
files; a missing sibling is reported as `missing-input`. The legacy reader
audits vertex, pixel, compute and mesh pairs, so `<id>-compute.bin` uses the
same compute node mask 1 default as the current hook.

## Stage and key

For a hook container, `native_stage` parses the `DXIL` or `ACCC` part and reads
the first vertex, pixel, compute or mesh program
(`crates/riptide-render/src/bin/native_pack_coverage.rs:487-502`). This mirrors
the loader's private reader. A legacy pair takes its stage from the stream's
`stage=vertex`/`stage=pixel` row with a nonzero `bytes=` value, as before.

The key is `native_pack_key(stage, container, node_mask, flags)`, so it includes
the translator fingerprint (`crates/riptide-render/src/roots.rs:38-50`).
`--node-mask` and `--flags` accept decimal or `0x` hex and default to 0. A
requested mask of 0 becomes 1 for compute, matching the #1066 writer rule; an
explicit nonzero mask is preserved, and graphics keep 0
(`crates/riptide-render/src/bin/native_pack_coverage.rs:317-323`).

## Translator fingerprint

`riptide_shader::emit::translation_fingerprint()` covers the translator source
hash, profile and features, every `VICTORY_*` switch and the host wave, heap and
view facts. The header prints its first 16 bytes as lowercase hex immediately
after the node-mask line, using the same `take(16)` shape as the loader's
`RIPTIDE_KEY_LOG` value
(`crates/riptide-loader/src/hle/native_pack.rs:173-180`):

```text
Keys use this build and its translation settings (node mask=0 [compute 1], flags=0).
fingerprint=64353539623661393363616664383461
```

Follow-up #1124 calls `riptide_render::host::configure_default()` before the
fingerprint is computed and before any key is derived
(`crates/riptide-render/src/bin/native_pack_coverage.rs:551-569`), the same call
`native_pack` makes. When no adapter is found the tool prints
`NATIVE-PACK host unknown; fingerprint keeps no host wave limit` and keeps the
translator's no-host defaults. On this evidence host the default adapter is an
NVIDIA device, so the tool prints `WAVE-HOST vendor=0x10de wave_max=32` and the
full fingerprint is 855 bytes (1710 hex digits); `native_pack --fingerprint`
reports `fp_len=855` for the same build. The configured-vendor test writes that
full hex beside the pack as `fixture.hsh.fingerprint`, the sidecar shape
`native_pack` emits, and the coverage tool accepts it unchanged. Every audited
key includes those host facts through `native_pack_flags`.

`--expect-fingerprint <hex>` accepts exactly the full fingerprint or exactly its
16-byte truncated form, in upper or lower case. A 16-byte value is compared with
`current[..16]`; the full value is compared with the whole current fingerprint.
Any other byte length (for example a 17-byte value), an odd number of hex
digits or a non-hex character is a usage error and exits 2. A mismatch writes
one `fingerprint-mismatch expected=... current=...` line and exits 2 from
`run_with_fingerprint` before `dump_inputs` or `PackReader::open` runs, so no
`present`, `missing`, `per-stage` or `totals` line is produced. A 16-byte
expected value prints the 16-byte prefixes; when the expected value is longer
than 16 bytes, both values are printed in full, so a difference after byte 16
cannot print two equal prefixes (`crates/riptide-render/src/bin/native_pack_coverage.rs:586-599`).
Omitting the flag changes nothing except the header line. These length limits
belong to the argument gate; the pack sidecar below accepts any non-empty
even-length hex.

The real CLI confirms both paths without reading the dump or pack, since these
paths do not exist:

```powershell
target\debug\native_pack_coverage.exe --expect-fingerprint 00000000000000000000000000000000 missing-dump missing.hsh
target\debug\native_pack_coverage.exe --expect-fingerprint zz missing-dump missing.hsh
$full = '00' * 855
target\debug\native_pack_coverage.exe --expect-fingerprint $full missing-dump missing.hsh
target\debug\native_pack_coverage.exe --expect-fingerprint 000000000000000000000000000000000 missing-dump missing.hsh
```

```text
fingerprint-mismatch expected=00000000000000000000000000000000 current=64353539623661393363616664383461
mismatch_exit=2
native_pack_coverage: --expect-fingerprint needs a full or 16-byte hex fingerprint
malformed_exit=2
full_mismatch_expected_hex=1710 full_mismatch_current_hex=1710 mismatch_exit=2
usage_17-byte_exit=2
```

The full-value mismatch line is 3459 characters on this host, with both the
expected and current values at their full 1710 hex digits. Passing that printed
current value back as the expected fingerprint passes the gate and reaches the
audit, which reports the deliberately missing dump path and exits 1.

## Pack fingerprint sidecar

`native_pack` writes `<pack>.fingerprint` beside every pack: one line with the
full fingerprint hex the entries were keyed with
(`crates/riptide-render/src/bin/native_pack.rs:168-191`). The coverage tool
reads it with `pack_fingerprint_path` and `read_pack_fingerprint`
(`crates/riptide-render/src/bin/native_pack_coverage.rs:131-151`) after the
`--expect-fingerprint` gate and before `audit` reads the dump or the pack. The
decoder matches the loader's rule
(`crates/riptide-loader/src/hle/native_pack.rs:64-81`): UTF-8, surrounding
whitespace ignored, any non-empty even-length hex. The decoded bytes must equal
the current fingerprint exactly; a 16-byte prefix is decoded but not accepted
when the current fingerprint is longer, because the loader compares the whole
value. A missing sidecar is not an error.

When the sidecar exists, the header gains its 16-byte prefix immediately after
the current fingerprint:

```text
fingerprint=64353539623661393363616664383461
pack-fingerprint=64353539623661393363616664383461
```

When it is absent, the same line says so and the audit is unchanged:

```text
fingerprint=64353539623661393363616664383461
pack-fingerprint=absent
```

A different sidecar writes one `pack-fingerprint-mismatch sidecar=... current=...`
line and exits 2 before the header, `dump_inputs` or any container row. Both
values always print in full, whatever the sidecar length: a 16-byte sidecar
prints its 32 hex digits and the current fingerprint prints all 1710 hex digits
on this host. This keeps a difference after byte 16 visible and makes the
16-byte prefix case name the full current value
(`crates/riptide-render/src/bin/native_pack_coverage.rs:601-619`). An empty,
odd-length, non-hex or unreadable sidecar is an error naming the sidecar path
and also exits 2 before the audit. The header lines themselves come from the
audit header (`crates/riptide-render/src/bin/native_pack_coverage.rs:436-440`).

On this host a 17-byte sidecar (`sidecar=ab` repeated 17 times) beside a
missing pack and dump printed exactly one `pack-fingerprint-mismatch` line, the
current value at its full 1710 hex digits, and exited 2.

## Report and exit code

Containers are deduplicated by stage and container bytes. One line per distinct
container names its source, stage, key and effective mask. The per-stage summary
ends with up to the first three missing keys for that stage:

```text
Coverage is limited to the supplied dump containers.
Keys use this build and its translation settings (node mask=0 [compute 1], flags=0).
fingerprint=64353539623661393363616664383461
pack-fingerprint=absent
present file=0000000000000001.bin stage=CS key=c79ca6083e7d4a823d920a55936964544f956c0894eece3b6e3c6146fea907b7 mask=1
missing file=0000000000000002.bin stage=CS key=f3cf768344b9ba4365145be7068fe2dd661ffbd2de9d88c0673e623867b7e8e8 mask=1
missing file=0000000000000003.bin stage=CS key=6ce3f9e957420caf6927f26c5d154b0332493a2e6cf7dbe4eeefc1ada397d0de mask=1
missing file=0000000000000004.bin stage=CS key=4ec4e3f833ea73df28cd98d5a1674dc40d28b31b1fc966e900483a7a97fe4009 mask=1
missing file=0000000000000005.bin stage=CS key=2210f437c6276eb7a0639c61d211974acc092db48a8a1798cac21467e1c2bb34 mask=1
unknown-stage file=ffffffffffffffff.bin reason=no vertex, pixel, compute or mesh program
per-stage stage=CS distinct=5 present=1 missing=4 first-missing=f3cf768344b9ba4365145be7068fe2dd661ffbd2de9d88c0673e623867b7e8e8,6ce3f9e957420caf6927f26c5d154b0332493a2e6cf7dbe4eeefc1ada397d0de,4ec4e3f833ea73df28cd98d5a1674dc40d28b31b1fc966e900483a7a97fe4009
totals distinct=6 present=1 missing=4 unknown-stage=1 missing-input=0
```

The exit status is 0 only when at least one container was audited and every
audited key is present. It is 1 when no container was audited, a key is
missing, a container has no known stage, or a legacy stream names an absent
container, so a rebuild gate fails on incomplete coverage. An empty dump
directory and an audit with zero distinct containers print `empty-audit
reason=no containers audited` before the totals and exit 1. It is 2 for
malformed arguments, a mismatched `--expect-fingerprint`, or a pack sidecar
that is stale, empty, malformed or unreadable; both gates run before the dump
is read, so such a run prints only the named line. The tests below call
`run_with` (which configures the host as `main` does) or
`run_with_fingerprint` after configuring a chosen vendor; the missing case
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
- `a_full_expected_fingerprint_mismatch_after_byte_sixteen_prints_both_values`
  changes byte 20 of the full fingerprint, checks the 16-byte prefix is
  unchanged, and checks the mismatch line carries both full 1710-hex-digit
  values and exits 2.
- `configured_vendor_matches_a_full_sidecar_fingerprint_and_derives_its_keys`
  captures the zero-host key and fingerprint, configures the NVIDIA vendor,
  checks both changed, builds the pack under the configured host, writes the
  full fingerprint as `fixture.hsh.fingerprint`, and checks the full value
  audits the present container and exits 0.
- `a_matching_pack_sidecar_prints_and_audits` writes the full current
  fingerprint as `fixture.hsh.fingerprint`, checks the header carries its
  `pack-fingerprint=` prefix, and checks the present container is audited and
  the run exits 0.
- `a_different_pack_sidecar_exits_two_without_auditing` changes byte 20 of the
  full sidecar, checks the 16-byte prefixes still match, and checks the single
  `pack-fingerprint-mismatch sidecar=... current=...` line carries both full
  values, exits 2 and has no header, `present` or `missing` row.
- `a_different_length_pack_sidecar_exits_two_with_full_values` writes valid
  hex sidecars of 17 bytes and one byte longer than the current fingerprint,
  which the loader decodes and refuses as stale, checks the single
  `pack-fingerprint-mismatch sidecar=... current=...` line carries both full
  values, and checks exit 2 with no header, `present` or `missing` row.
- `a_sixteen_byte_pack_sidecar_prefix_is_a_mismatch` writes the current
  fingerprint's 16-byte prefix, checks it is stale under the loader's exact
  comparison, and checks the line carries the 32-digit sidecar and the full
  current value.
- `a_pack_sidecar_mismatch_is_the_only_output_before_any_read` puts a stale
  sidecar next to a missing pack and passes a missing dump; it checks the exact
  one-line output and exit 2, proving the audit never reads either path.
- `a_malformed_pack_sidecar_exits_two_without_auditing` writes a non-hex,
  odd-length, empty, whitespace-only and non-UTF-8 sidecar and checks each run
  exits 2 with no audit output.
- `an_absent_pack_sidecar_is_reported_and_audits` leaves the sidecar out,
  checks `pack-fingerprint=absent`, and checks the present container is still
  audited and the run exits 0.
- `malformed_expected_fingerprint_is_a_usage_error` passes non-hex, short, odd,
  15-byte, 17-byte and 33-hex-digit values and checks `parse_args` rejects them
  and the CLI exits 2.

```text
running 23 tests
test tests::a_different_expected_fingerprint_exits_two_without_auditing ... ok
test tests::a_full_expected_fingerprint_mismatch_after_byte_sixteen_prints_both_values ... ok
test tests::a_malformed_pack_sidecar_exits_two_without_auditing ... ok
test tests::a_different_length_pack_sidecar_exits_two_with_full_values ... ok
test tests::an_unknown_stage_alone_fails_the_gate ... ok
test tests::dump_and_key_options_parse ... ok
test tests::a_matching_pack_sidecar_prints_and_audits ... ok
test tests::a_pack_sidecar_mismatch_is_the_only_output_before_any_read ... ok
test tests::a_sixteen_byte_pack_sidecar_prefix_is_a_mismatch ... ok
test tests::a_stream_without_an_audited_container_fails_the_gate ... ok
test tests::an_absent_pack_sidecar_is_reported_and_audits ... ok
test tests::an_empty_dump_directory_fails_with_a_named_reason ... ok
test tests::a_fully_covered_dump_exits_success ... ok
test tests::configured_vendor_matches_a_full_sidecar_fingerprint_and_derives_its_keys ... ok
test tests::a_different_pack_sidecar_exits_two_without_auditing ... ok
test tests::dump_containers_report_per_stage_hits_misses_and_gate ... ok
test tests::explicit_node_mask_and_flags_select_the_pack_key ... ok
test tests::header_carries_the_translation_fingerprint ... ok
test tests::legacy_compute_uses_the_console_node_mask ... ok
test tests::legacy_mesh_uses_the_graphics_node_mask ... ok
test tests::legacy_stream_pairs_still_audit ... ok
test tests::malformed_expected_fingerprint_is_a_usage_error ... ok
test tests::matching_expected_fingerprint_audits ... ok
test result: ok. 23 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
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

The pack format, key derivation, roots module, `native_pack` writer, loader and
glossary are unchanged. Only the coverage reader, its inline tests, this entry
and the generated evidence index are touched. The audit rows are unchanged; the
header prints the 16-byte current and pack fingerprint prefixes,
`--expect-fingerprint` and the pack sidecar add pre-audit gates, #1124
configures the host before either runs, `--expect-fingerprint` keeps the
16-byte-or-full rule, and #1137 makes the sidecar accept any non-empty
even-length hex and print full values for any mismatch.
