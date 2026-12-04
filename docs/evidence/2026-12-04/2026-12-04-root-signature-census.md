command: cargo run -q -p riptide-verify --example root_signature_census -- <decoded call-48-root.dxbc>
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; committed 152-byte fixture; no GPU; no title
result: The only committed RTS0 fixture is version 1 (root signature 1.0) with one constant block, one SRV root descriptor and two UAV root descriptors; no version 3 (1.2) entry exists. Synthetic tests cover versions 1, 2 and the unsupported version 3.
title: Root-signature version and parameter-kind census (#562)

# Root-signature version and parameter-kind census (#562)

`crates/riptide-verify/examples/root_signature_census.rs` reads a DXBC file's single
`RTS0` part (or a bare payload) and reports the version and the top-level parameter
kinds. Versions 1 (1.0) and 2 (1.1) share the 12-byte parameter record; version 3
(or anything else) is counted and reported as unsupported instead of being parsed
with a guessed stride.

## Committed fixture

Decoded `crates/riptide-verify/tests/fixtures/call-48-root.dxbc.hex`
(SHA-256 `853ba7ea76baef782fc93f9df4b40e40b74602cd4fa70d318e32a57a572c7dc3`):

```text
$ cargo run -q -p riptide-verify --example root_signature_census -- call-48-root.dxbc
call-48-root.dxbc: RTS0 version=1 (1.0) supported=true parameters=4 samplers=0
  kind 1 (32-bit constants): 1
  kind 3 (SRV root descriptor): 1
  kind 4 (UAV root descriptor): 2
```

## Tests

```text
$ cargo test --locked -p riptide-verify --example root_signature_census
running 4 tests
test tests::counts_a_one_point_oh_parameter_kind ... ok
test tests::counts_a_one_point_one_parameter_kind ... ok
test tests::reports_a_newer_version_without_guessing_its_stride ... ok
test tests::a_truncated_parameter_table_is_named ... ok
test result: ok. 4 passed; 0 failed
```

## Boundary

- **No 1.2 / version-3 RTS0 entry exists in the audited inputs.** The only committed
  root-signature fixture is version 1; the synthetic 1.1 test is version 2. Per the
  issue's stop condition, 1.2 is recorded as not present and parsing stops there.
- Root descriptors do occur (kinds 3/4 in the fixture). `audit_rootbind` counts each
  as one register but cannot validate from `RTS0` alone whether PSV0 expects a typed,
  structured or counter-backed view; that view kind lives in the shader/resource
  declaration. This boundary is unchanged and named in
  `docs/evidence/2026-12-03/2026-12-03-rootbind-audit.md`.
- The title pack is not in this repository (no game data), so a pack-wide census needs
  a user-supplied pack and the same example over its extracted `RTS0` entries.
