command: cargo test --locked -p riptide-render
date: 2026-12-07
host: Windows 11 Pro 10.0.26200; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: An unknown vendor clears the process-wide translator wave cap and returns the pack key to its pre-NVIDIA value; the new host regression fails under the issue's keep-previous-max mutation, and the crate suite, fmt, clippy and repository checks pass
title: Prove an unknown vendor resets the wave cap (#1240, claim #1354)

# Prove an unknown vendor resets the wave cap (#1240, claim #1354)

`host::apply` (`crates/riptide-render/src/host.rs:44-47`) gives the process-wide
translator one host's wave cap, and the cap joins the translator fingerprint
(`crates/riptide-shader/src/emit/mod.rs:405-429`). The existing test applied
NVIDIA then AMD, so it exercised 32 then 64, but never an unknown vendor after a
known one. A sticky cap would leave a later unknown-vendor host keyed as NVIDIA
and could serve that host a pack it does not match. Issue #1240 and claim #1354
ask for that missing regression.

## Change

Test only, in `crates/riptide-render/src/host.rs:206-234`. The new test normalizes
to the no-host-specific default, records the unknown-vendor fingerprint, applies
NVIDIA, asserts the cap is 32 and the fingerprint changed, then applies
`waves_for_vendor(0xffff)` and asserts `profile.max == 0`,
`host_settings()[0] == 0`, and `translation_fingerprint()` equals the recorded
pre-NVIDIA value.

No production change was needed. `set_host_max_wave`
(`crates/riptide-shader/src/emit/lower.rs:1422-1424`) stores its argument
unconditionally, so `apply` already resets the cap to 0 for an unknown vendor.
The test is therefore a regression guard, and the issue's mutation is the red
demonstration.

## Red-first: the issue's mutation

The test was written before the mutation. To prove it catches a sticky cap, the
reset was temporarily broken exactly as the issue describes, keeping the previous
max when `profile.max == 0`:

```rust
pub fn apply(profile: HostWaves) -> HostWaves {
    if profile.max != 0 {
        riptide_shader::emit::set_host_max_wave(profile.max);
    }
    profile
}
```

The focused test then failed on the reset assertion (the mutation adds two lines
above the test, so the assertion is at line 226 in this run), exit 101:

```powershell
cargo test --locked -p riptide-render --lib host::tests::an_unknown_vendor_clears_the_wave_cap_and_restores_the_pack_key -- --nocapture
```

```text
running 1 test
test host::tests::an_unknown_vendor_clears_the_wave_cap_and_restores_the_pack_key ... FAILED

failures:

failures:
    host::tests::an_unknown_vendor_clears_the_wave_cap_and_restores_the_pack_key

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.00s

thread 'host::tests::an_unknown_vendor_clears_the_wave_cap_and_restores_the_pack_key' (35616) panicked at crates\riptide-render\src\host.rs:226:9:
assertion `left == right` failed: an unknown vendor must clear the previous host's wave cap
  left: 32
 right: 0
note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
error: test failed, to rerun pass `-p riptide-render --lib`
```

The mutation was reverted, and `apply` is byte-identical to its committed form
again.

## Green

With the reset restored, the focused test passes:

```powershell
cargo test --locked -p riptide-render --lib host::tests::an_unknown_vendor_clears_the_wave_cap_and_restores_the_pack_key -- --nocapture
```

```text
running 1 test
test host::tests::an_unknown_vendor_clears_the_wave_cap_and_restores_the_pack_key ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 34 filtered out; finished in 0.00s
```

## Verification

The full crate suite exits 0. These are all of its `test result:` lines; the GPU
and window tests stay ignored as before.

```powershell
cargo test --locked -p riptide-render
```

```text
test result: ok. 34 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 41 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.03s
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
test result: ok. 6 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.09s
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
FMT_EXIT=0
CLIPPY_EXIT=0
```

## Repository checks

The index is regenerated from the new entry, then checked. The changed-entry
gate, payload guard, citation and anchor checks read the committed diff and tree.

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
wrote docs/evidence/INDEX.md (363 entries; 0 missing dates)
docs/evidence/INDEX.md is up to date
checked 363 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale
anchor-check: checked 50 anchor link(s) in 431 file(s); 0 problem(s); skipped 30 out-of-scope link(s)
payload-guard: checked 3 path(s); 0 problem(s)
```

## Review follow-up

An independent reviewer checked `f245dea..ea05503` and approved with no critical
or important findings. One minor item was in scope and fixed before the push:
the `HOST` comment (`crates/riptide-render/src/host.rs:155-156`) said the existing
test was the only one changing the process-wide settings; it now says every test
that changes them holds the lock.

The reviewer also noted a pre-existing, very low-probability race:
`the_pack_key_covers_state_stage_and_container`
(`crates/riptide-render/src/roots.rs:363-374`) reads
`translation_fingerprint()` through `native_pack_key` without the `HOST` lock.
That file is outside this claim's scope and this change does not introduce or
widen the race, so it is reported here rather than fixed.

## Upstream merge

`upstream/master` moved from `f245dea` to `35e4c44` before the push, so the
branch merged `upstream/master` rather than rebasing. The first suite run after
the merge hit a transient empty `riptide-shader` build-script scan: the build
output held the empty FNV seed as `VICTORY_SHADER_SOURCE_HASH` and an empty
`VICTORY_SHADER_SWITCHES`, which failed `native_pack`'s
`fingerprint_parts_matches_the_real_fingerprint_layout` at
`!switches.is_empty()`. `cargo clean -p riptide-shader` and a full rerun
regenerated the switch list and every test passed. The build script treats a
`read_dir` error as an empty source tree (`crates/riptide-shader/build.rs:9-12`);
that is pre-existing and outside this claim. The repository checks above were
re-run on the merged tree and reported the same counts.
