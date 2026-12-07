title: Pin the native_pack merge to the adapter wave profile (#736, claim #1332)
command: cargo test --locked -p riptide-render --test native_pack
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; Rust 1.98.1; NVIDIA GeForce RTX 5080 (PCI vendor 0x10de, wave_max=32); no GPU workload and no title launch
result: The merge row key now applies an explicit HostWaves profile; a synthetic NVIDIA wave-32 row is found only at wave 32, an AMD wave-64 row only at wave 64, and a wave-0 row matches neither. The merge wrappers write the sidecar for the profile they are given, and a manifest row translates under that profile before it is keyed. The targeted test, the 41 bin tests and the full riptide-render crate pass, with fmt and clippy clean.

# Pin the native_pack merge to the adapter wave profile (#736, claim #1332)

`native_pack --merge` and `--merge-manifest` extracted the same row-key path
into a function taking a `HostWaves` profile. The translator fingerprint
includes the host wave cap, so the profile is part of the pack key: the offline
merge and the runtime lookup must be given the same profile or every row misses.
The old wave-0 bug translated and keyed a merge manifest with `host_settings[0]
= 0` while the runtime used the adapter's 32, silently missing 60,111 of 60,112
shaders (see `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md`).

## Seam

- `crates/riptide-render/src/roots.rs`: `native_pack_key_for_profile` applies
  the profile and derives the lookup key; `native_pack_add_for_profile` applies
  it and adds the translated row to the pack builder. Both are the
  `native_pack` merge row-key path.
- `crates/riptide-render/src/bin/native_pack.rs`: `merge_packs_with_profile` and
  `merge_manifest_with_profile` take the profile; `manifest_row_outcome` takes it
  and applies it before translation, so the emitted DXIL and the pack key are
  produced under the same profile even if a caller forgets. `default_profile()`
  still calls `configure_default()` and keeps the old warning and wave-0 fallback
  when no adapter exists, so the CLI default is unchanged.
- `crates/riptide-render/tests/native_pack.rs`: builds a synthetic compute row
  under each profile and asserts the row is found only under the profile it was
  keyed for. Wave 0 is tested as the unknown-host profile and matches neither
  NVIDIA's wave 32 nor AMD's wave 64.
- The bin unit tests also call `merge_packs_with_profile` and
  `merge_manifest_with_profile` directly with an empty pack, resetting the
  process-wide wave to 0 first, and assert each writes the AMD sidecar. A fake
  translate closure in `manifest_row_outcome` records the wave it ran under and
  asserts it is 64 before the row is keyed.

## Red first

The test was added before the two functions existed. It failed to compile:

```text
error[E0425]: cannot find function `native_pack_add_for_profile` in module `riptide_render::roots`
   --> crates\riptide-render\tests\native_pack.rs:195:42
    |
195 |         let key = riptide_render::roots::native_pack_add_for_profile(
    |                                          ^^^^^^^^^^^^^^^^^^^^^^^^^^^ not found in `riptide_render::roots`
error[E0425]: cannot find function `native_pack_key_for_profile` in module `riptide_render::roots`
   --> crates\riptide-render\tests\native_pack.rs:214:53
    |
214 |             let lookup_key = riptide_render::roots::native_pack_key_for_profile(
    |                                                     ^^^^^^^^^^^^^^^^^^^^^^^^^^^ not found in
`riptide_render::roots`
error: could not compile `riptide-render` (test "native_pack") due to 2 previous errors
warning: build failed, waiting for other jobs to finish...
```

To prove the test catches the bug class and not just the missing names, the
profile application was temporarily removed from both helpers (the helpers
ignored `profile`). The test then failed exactly as the wave-0 bug would:

```text
running 1 test
test a_synthetic_row_is_found_only_under_the_profile_it_was_keyed_for ... FAILED

thread 'a_synthetic_row_is_found_only_under_the_profile_it_was_keyed_for' (35848) panicked at crates\riptide-render\tests\native_pack.rs:223:13:
assertion `left == right` failed: a nvidia row (wave 32) must be found only under its own profile; lookup amd (wave 64) returned found=true
  left: true
 right: false
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 5 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-render --test native_pack`
```

The profile application was restored before the next mutation.

A second mutation removed the profile application at the top of
`manifest_row_outcome`, leaving only the key helpers to apply it. The new bin
test then failed because the shader was translated at wave 0 and would have been
keyed at AMD wave 64, the blob/key mismatch this issue prevents:

```text
running 1 test
test tests::a_manifest_row_translates_and_keys_under_its_profile ... FAILED

thread 'tests::a_manifest_row_translates_and_keys_under_its_profile' (37416) panicked at crates\riptide-render\src\bin\native_pack.rs:1603:9:
assertion `left == right` failed: manifest_row_outcome translated before it applied the AMD profile
  left: Some(0)
 right: Some(64)
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 40 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-render --bin native_pack`
```

The top-level application was restored before the next mutation.

A third mutation removed the profile application at the start of
`merge_packs_with_profile`, the function the sidecar test calls. The sidecar test
then failed closed: `check_merge_source` refused the AMD sidecar against the
wave-0 current fingerprint and exited 2. The two long fingerprint hex strings are
elided below (`<...>`); the command, refusal and exit are exact.

```text
running 1 test
NATIVE-PACK merge refused: existing pack ...\existing.hsh was built with fingerprint <AMD wave-64 fingerprint> but the current fingerprint is <wave-0 fingerprint>; rebuild it with `native_pack <container> <out.hsh> [node_mask] [flags]` before merging
error: test failed, to rerun pass `-p riptide-render --bin native_pack`

Caused by:
  process didn't exit successfully: ...\native_pack-...exe merge_entries_write_the_sidecar_for_the_profile_they_are_given --nocapture (exit code: 2)
```

The profile application was restored before the green run below.

## Green

```text
cargo test --locked -p riptide-render --test native_pack
running 6 tests
test single_input_output_alias_is_refused_before_reading ... ok
test merge_output_aliasing_existing_or_container_is_refused ... ok
test merge_manifest_output_aliasing_a_row_container_is_refused ... ok
test merge_manifest_rejects_a_malformed_row_with_its_line_before_writing ... ok
test a_synthetic_one_entry_pack_reports_match_and_mismatch ... ok
test a_synthetic_row_is_found_only_under_the_profile_it_was_keyed_for ... ok
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.26s
```

```text
cargo test --locked -p riptide-render --bin native_pack
running 41 tests
...
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
```

```text
cargo test --locked -p riptide-render
   lib 33 passed; 1 ignored
   native_pack bin 41 passed
   native_pack_coverage bin 27 passed
   native_pack integration 6 passed
   all other suites passed
   0 failed
```

## Gates

```text
cargo fmt --all -- --check
exit=0

cargo clippy --locked -p riptide-render --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s)
exit=0
```

No GPU test ran and the title was not started.
