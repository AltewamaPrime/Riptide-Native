command: cargo test --locked -p riptide-render --test native_pack
date: 2026-12-05
host: Windows 11 Pro 10.0.26200; Rust 1.98.1; NVIDIA GeForce RTX 5080 (PCI vendor 0x10de, wave_max=32); WSL2 Kali GNU/Linux Rolling, Rust 1.99.1 stable; no GPU workload and no title launch
result: native_pack --fingerprint prints one profile line with the source-hash prefix, every VICTORY_* switch, wave/RDNA, heap/raw/loop limits and the 16-byte fingerprint hex prefix; a synthetic one-entry pack reports match=true at the build profile and match=false after a VICTORY_GROUP_SYNC change; the integration test and a direct --fingerprint exit 0 on Linux.
title: Add native_pack --fingerprint (#737, claim #974)

# Add native_pack --fingerprint (#737, claim #974)

`native_pack` already printed `fp`, `fp_len`, `flags` and `flags_len` only
while translating or merging. A pack built with a different host wave, switch
value or limit could therefore match the visible fingerprint prefix while every
key missed. The new `--fingerprint` command prints the profile and, when given a
pack, its first key prefix and a match result.

## What the command prints

One profile line:

```text
NATIVE-PACK fingerprint source=<16-char source hash> debug_assertions=<bool> diagnostics=<bool> switches=<VICTORY_NAME=value|<unset>,...> wave=<u32> rdna=<u32> heap=<u32> raw=<u32> loop=<u32> opt=<u32> group_sync=<u8> hex=<16-byte fingerprint hex> fp_len=<bytes>
```

The source hash, profile flags and switch values are read from
`riptide_shader::emit::translation_fingerprint()`; that is the only public copy
of the build-time values, and it is the same byte sequence the pack key joins.
The `hex` field is the existing `fp` convention: the first 16 bytes of the
fingerprint, with the full length in `fp_len`.

With a pack, one more line:

```text
NATIVE-PACK pack stage=<stage> first=<first-key prefix> key=<derived-key prefix|-> match=<true|false>
```

`first` is the first directory entry. The command reads only the v1 header
(44 bytes) and the first directory entry (81 bytes) from the pack; it does not
read the blob payload or walk the rest of the index, so a later directory
problem can only be seen by the build and merge paths, which still use
`PackReader`. A source container is also accepted. The command then derives the
key from that container with the pack's first stage and the current profile,
and `match=true` means the full 32-byte keys are equal. Without the source the
key cannot be re-derived from the pack, so `match=false` and `key=-`; the help
says this.

## Exact profile line

The fixed-profile unit test pins the whole line:

```rust
fn a_fixed_profile_formats_the_exact_fingerprint_line() {
    let profile = ProfileLine {
        source_prefix: "0123456789abcdef".into(),
        switches: vec![
            ("VICTORY_GROUP_SYNC".into(), Some("2".into())),
            ("VICTORY_SHADER_OPT".into(), None),
        ],
        wave: 32,
        rdna: 0,
        heap: 1_048_576,
        raw: 0,
        loops: 1_048_576,
        opt: 63,
        group_sync: 2,
        debug_assertions: false,
        diagnostics: false,
        hex: "30313233343536373839616263646566".into(),
        fingerprint_len: 16,
    };
    assert_eq!(
        profile.render(),
        "NATIVE-PACK fingerprint source=0123456789abcdef debug_assertions=false \
         diagnostics=false switches=VICTORY_GROUP_SYNC=2,VICTORY_SHADER_OPT=<unset> \
         wave=32 rdna=0 heap=1048576 raw=0 loop=1048576 opt=63 group_sync=2 \
         hex=30313233343536373839616263646566 fp_len=16"
    );
}
```

```text
cargo test --locked -p riptide-render --bin native_pack
...
test tests::a_fixed_profile_formats_the_exact_fingerprint_line ... ok
...
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The same suite checks the parser against the real `translation_fingerprint()`:
the 32-hex source, the switch names, and the 25-byte host tail (wave, RDNA,
heap, raw views, loop limit, group sync, shader opt). It also checks that
`profile_line` maps each of those values into its own field.

## Real profile line

```powershell
target\debug\native_pack.exe --fingerprint
```

```text
WAVE-HOST vendor=0x10de wave_max=32
NATIVE-PACK fingerprint source=705d644b25ce89c1 debug_assertions=true diagnostics=false switches=VICTORY_BVH_BOUNDS=<unset>,VICTORY_BVH_FENCES=<unset>,VICTORY_DESC_WHY=<unset>,VICTORY_EARLY_DEPTH=<unset>,VICTORY_F16_NEAREST=<unset>,VICTORY_FILTER_3D=<unset>,VICTORY_FIRSTLANE_OWN=<unset>,VICTORY_FIRST_HALF=<unset>,VICTORY_FOLD_DUMP=<unset>,VICTORY_FORMS=<unset>,VICTORY_GROUP_SYNC=<unset>,VICTORY_HELPER_OWN=<unset>,VICTORY_HOST_FLOAT=<unset>,VICTORY_LDS_BOUNDS=<unset>,VICTORY_LDS_FIRST_INIT=<unset>,VICTORY_LDS_LOOP_ATOMICS=<unset>,VICTORY_LOOPS_WAVE=<unset>,VICTORY_MESH_OUTPUT_STRICT=<unset>,VICTORY_RDNA_FLOAT=<unset>,VICTORY_SHADER_CENSUS=<unset>,VICTORY_SHADER_LOOP_LIMIT=<unset>,VICTORY_SHADER_OPT=<unset>,VICTORY_SHADER_SOURCE_HASH=<unset>,VICTORY_SHADER_SWITCHES=<unset>,VICTORY_STRICT_JOINS=<unset>,VICTORY_WATER_ALL_WRITE=<unset>,VICTORY_WATER_LOCAL_PLAIN=<unset>,VICTORY_WATER_TILE_APPEND=<unset>,VICTORY_WAVE_DEEP_SKIPS=<unset>,VICTORY_WAVE_FOLDED=<unset>,VICTORY_WAVE_FOLDED_ONLY=<unset>,VICTORY_WAVE_FOLDED_SKIP=<unset>,VICTORY_WAVE_LOCAL=<unset>,VICTORY_WAVE_OWN_BITS=<unset>,VICTORY_WAVE_WHY=<unset>,VICTORY_WAVE_WIDE=<unset> wave=32 rdna=0 heap=0 raw=0 loop=1048576 opt=63 group_sync=2 hex=37303564363434623235636538396331 fp_len=855
```

Exit 0. This is a debug build, so `debug_assertions=true`; `wave=32` is the
NVIDIA adapter's cap.

## Synthetic one-entry pack

The committed integration test builds the pack with
`PackBuilder::add(Stage::Cs, source, native_pack_flags(0, 0), blob)`, writes it
and runs the binary. The same fixture produced the CLI lines below:

```powershell
$dir = Join-Path $env:TEMP 'opencode\rt-737-fingerprint'
target\debug\native_pack.exe --fingerprint "$dir\pack.hsh" "$dir\source.xsc"
```

```text
NATIVE-PACK pack stage=CS first=1c45e76670c94118 key=1c45e76670c94118 match=true
```

With the profile changed when the command runs:

```powershell
$dir = Join-Path $env:TEMP 'opencode\rt-737-fingerprint'
$env:VICTORY_GROUP_SYNC='0'
target\debug\native_pack.exe --fingerprint "$dir\pack.hsh" "$dir\source.xsc"
Remove-Item Env:\VICTORY_GROUP_SYNC
```

```text
NATIVE-PACK pack stage=CS first=1c45e76670c94118 key=1c8aadfa1ab612ac match=false
```

Without the source:

```powershell
$dir = Join-Path $env:TEMP 'opencode\rt-737-fingerprint'
target\debug\native_pack.exe --fingerprint "$dir\pack.hsh"
```

```text
NATIVE-PACK pack stage=CS first=1c45e76670c94118 key=- match=false
```

Exit 0 for all three. The integration test asserts the same three results:

```text
cargo test --locked -p riptide-render --test native_pack
running 3 tests
test a_synthetic_one_entry_pack_reports_match_and_mismatch ... ok
test merge_output_aliasing_existing_or_container_is_refused ... ok
test single_input_output_alias_is_refused_before_reading ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

## Help

```powershell
target\debug\native_pack.exe --help
```

```text
usage: native_pack <container> <out.hsh> [node_mask] [flags]
       native_pack --merge <out.hsh> <existing.hsh> <container>...
       native_pack --fingerprint [<pack.hsh> [<container> [node_mask] [flags]]]

Translate one native console container into a one-entry pack, merge packs,
or print the translation profile.

  --fingerprint            Print the derived translation fingerprint as one line:
                           source-hash prefix, every VICTORY_* switch value,
                           host wave/RDNA, view-heap/raw-view/loop limits, and
                           the 16-byte fingerprint hex prefix with its length.
  <pack.hsh>               Also print the pack's first key prefix. Without a
                           source container the key cannot be re-derived, so
                           match=false.
  <container>              Also derive the key from this source container and
                           report match=true when it equals the pack's first key.
  [node_mask] [flags]      Key arguments for <container> (default 0 0).

  --merge                  Merge translated containers into an existing pack.

Options:
  -h, --help               Print this help.
```

Exit 0. The default `<container> <out.hsh>` and `--merge` paths are unchanged.

## Linux

WSL2 Kali GNU/Linux Rolling has Rust 1.99.1 stable; the repository's pinned
1.98.1 toolchain is not installed there, so this run overrides the toolchain
file. The integration test uses the same synthetic one-entry pack:

```bash
cd /mnt/c/Users/Usuario/.local/share/opencode/worktree/e1240148c0a407295c60373ecfdd7f06b713d925/feat-737-native-pack-fingerprint
export RUSTUP_HOME=/home/alt/.rustup RUSTUP_TOOLCHAIN=stable
export CARGO_HOME=/tmp/rt717-cargo CARGO_TARGET_DIR=/tmp/rt717-target
export PATH=/home/alt/.cargo/bin:$PATH
cargo test --locked -p riptide-render --test native_pack
```

```text
running 3 tests
test single_input_output_alias_is_refused_before_reading ... ok
test merge_output_aliasing_existing_or_container_is_refused ... ok
test a_synthetic_one_entry_pack_reports_match_and_mismatch ... ok
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The bin tests pass on the same host (`18 passed; 0 failed`). A direct profile
run has no adapter, so the host tail is zero, and exits 0:

```bash
/tmp/rt717-target/debug/native_pack --fingerprint
echo "fingerprint_exit=$?"
```

```text
NATIVE-PACK host unknown; fingerprint keeps no host wave limit
NATIVE-PACK fingerprint source=705d644b25ce89c1 debug_assertions=true diagnostics=false switches=VICTORY_BVH_BOUNDS=<unset>,VICTORY_BVH_FENCES=<unset>,VICTORY_DESC_WHY=<unset>,VICTORY_EARLY_DEPTH=<unset>,VICTORY_F16_NEAREST=<unset>,VICTORY_FILTER_3D=<unset>,VICTORY_FIRSTLANE_OWN=<unset>,VICTORY_FIRST_HALF=<unset>,VICTORY_FOLD_DUMP=<unset>,VICTORY_FORMS=<unset>,VICTORY_GROUP_SYNC=<unset>,VICTORY_HELPER_OWN=<unset>,VICTORY_HOST_FLOAT=<unset>,VICTORY_LDS_BOUNDS=<unset>,VICTORY_LDS_FIRST_INIT=<unset>,VICTORY_LDS_LOOP_ATOMICS=<unset>,VICTORY_LOOPS_WAVE=<unset>,VICTORY_MESH_OUTPUT_STRICT=<unset>,VICTORY_RDNA_FLOAT=<unset>,VICTORY_SHADER_CENSUS=<unset>,VICTORY_SHADER_LOOP_LIMIT=<unset>,VICTORY_SHADER_OPT=<unset>,VICTORY_SHADER_SOURCE_HASH=<unset>,VICTORY_SHADER_SWITCHES=<unset>,VICTORY_STRICT_JOINS=<unset>,VICTORY_WATER_ALL_WRITE=<unset>,VICTORY_WATER_LOCAL_PLAIN=<unset>,VICTORY_WATER_TILE_APPEND=<unset>,VICTORY_WAVE_DEEP_SKIPS=<unset>,VICTORY_WAVE_FOLDED=<unset>,VICTORY_WAVE_FOLDED_ONLY=<unset>,VICTORY_WAVE_FOLDED_SKIP=<unset>,VICTORY_WAVE_LOCAL=<unset>,VICTORY_WAVE_OWN_BITS=<unset>,VICTORY_WAVE_WHY=<unset>,VICTORY_WAVE_WIDE=<unset> wave=0 rdna=0 heap=0 raw=0 loop=1048576 opt=63 group_sync=2 hex=37303564363434623235636538396331 fp_len=855
fingerprint_exit=0
```

## Gates

```text
cargo test --locked -p riptide-render
  lib 33 passed, 1 ignored; native_pack bin 18 passed;
  native_pack test 3 passed; all other suites passed; 0 failed
cargo fmt --all -- --check
  exit 0
cargo clippy --locked -p riptide-render --all-targets -- -D warnings
  exit 0
```

No GPU test ran and the title was not started.
