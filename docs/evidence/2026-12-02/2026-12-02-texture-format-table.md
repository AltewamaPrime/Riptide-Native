command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-texture
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the new per-format table passes on the current tree; mutating 191 back to 4 bytes makes it fail with the exact format/bytes pair; restoring the tree passes the complete crate.

## Table test

`cargo +1.98.1 test --locked -p riptide-texture --test format_table`

```text
running 2 tests
test every_accepted_format_has_its_documented_size ... ok
test formats_without_a_layout_are_unsupported ... ok
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The table covers every accepted arm of `format()`: RGBA/BGRA, R16/R32/R8,
R10G10B10A2, B5G6R5/B5G5R5A1, B4G4R4A4, BC1/BC4 (8-byte, 4x4, 2D),
BC2/BC3/BC5/BC6H/BC7 (16-byte, 4x4, 2D), the depth/stencil pairs, the console-only
116/117/118-120 values, sampler feedback 189/190 and A4B4G4R4 191. Source comments point
at Microsoft's DXGI_FORMAT page; console-only rows say they are not in the current header.

## Proving the table bites

Temporary mutation: move 191 back to the 4-byte arm.

```text
assertion `left == right` failed: A4B4G4R4_UNORM (DXGI format 191)
  left: Ok(Format { bytes: 4, block: 1, stencil: false })
 right: Ok(Format { bytes: 2, block: 1, stencil: false })
...
test result: FAILED. 1 passed; 1 failed; 0 ignored; 0 measured; 0 filtered out
```

The source was restored immediately; the final tree has no `src/` change.

## Restored full crate

```text
unittests:              24 passed
tests/format_table.rs:   2 passed
tests/reference_decode:  2 passed
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-texture --all-targets -- -D warnings` clean.

## Scope

One test file and one evidence file. No `src/` or layout change. No title, network or game
data.
