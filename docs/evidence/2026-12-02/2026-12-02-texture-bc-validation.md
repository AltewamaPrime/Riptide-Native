command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-texture
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: Layout::new now rejects block=4 outside a 2D texture or with an 8/16-byte block; the texture suite is 24 unit + 2 reference tests.

## Change

Before, `Layout::new` accepted `block = 4` with any dimension and with
`element_bytes` 1, 2 or 4. Block-compressed DXGI formats are 2D resources with 8-byte
(BC1/BC4) or 16-byte (BC2/BC3/BC5/BC6H/BC7) blocks. The validation is now:

```text
d.block == 1
|| (d.dimension == Dimension::Tex2d && matches!(d.element_bytes, 8 | 16))
```

The new test proves both sides: BC1 and BC7 2D layouts still pass, while BC with
Tex1d, Tex3d, 4-byte or 2-byte blocks returns `Error::Invalid`.

## Tests

```text
Running unittests src/lib.rs
test result: ok. 24 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/reference_decode.rs
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

`cargo +1.98.1 fmt --all -- --check` clean.
`cargo +1.98.1 clippy -p riptide-texture --all-targets -- -D warnings` clean.

## Scope

One validation clause and one test. No layout algorithm change. No title, network or game
data.
