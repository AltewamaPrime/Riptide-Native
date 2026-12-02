command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-pe
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: the invalid synthetic TLS test failed before the SizeOfImage bound and passes after; the valid inside-image callback still parses; the riptide-pe suite is 18 unit + 7 pdata, with the real-title test ignored.

## Before the bound

`cargo +1.98.1 test --locked -p riptide-pe rejects_tls_callback_outside_the_image`

```text
test image::tests::rejects_tls_callback_outside_the_image ... FAILED
panicked at crates/riptide-pe/src/image.rs:
a TLS callback at RVA == SizeOfImage must be rejected
test result: FAILED. 0 passed; 1 failed; 0 ignored; 16 filtered out
```

The synthetic image sets a TLS callback VA to `image_base + 0x2000`; the image's
`SizeOfImage` is `0x2000`. `va_to_rva` only checked the VA against `image_base` and
`u32`, so `parse_tls` returned `Ok` with RVA `0x2000`. A second synthetic image uses a
callback at `image_base + 0x1040` (inside the only section) and asserts that valid TLS
still parses to `[0x1040]`.

## After the bound

`cargo +1.98.1 test --locked -p riptide-pe`

```text
Running unittests src/lib.rs
test result: ok. 18 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/pdata.rs
test result: ok. 7 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

Running tests/title.rs
test result: ok. 0 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
```

## Scope

`parse_tls` now receives `SizeOfImage` and `va_to_rva` rejects any RVA at or beyond it.
Valid images are unchanged. The test builds a minimal PE32+ with a TLS directory and a
callback at RVA == `SizeOfImage`, so it fails loudly if the bound is removed.
