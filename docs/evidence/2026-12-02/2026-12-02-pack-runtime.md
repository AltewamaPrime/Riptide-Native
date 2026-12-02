command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-pack --test pack_runtime -- --nocapture && cargo +1.98.1 test --locked -p riptide-pack && cargo +1.98.1 build --locked -p riptide-pack --example lookup
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: a 1,000-entry pack answers 10,000 lookups with exactly 1,000 blob hashes; corrupt blobs and roots are named; the manifest and lookup example build and pass.

# Runtime pack consumption (#243)

`PackReader` owns the `.hsh` bytes, validates the header/directory/root on `open`, and verifies each blob hash only on its first `lookup`. `Pack::lookup` uses the same lazy verifier on the borrowed reader. `Pack::entries` yields `Entry { key, blob_range, blob_hash }` without copying blobs.

## 1,000-entry / 10,000-lookup run

```text
cargo +1.98.1 test --locked -p riptide-pack --test pack_runtime -- --nocapture
running 2 tests
test an_empty_reader_answers_a_named_miss ... ok
lookups=10000 blob_hashes=1000 entries=1000
test thousand_entry_reader_hashes_each_blob_once ... ok
test result: ok. 2 passed; 0 failed; 0 ignored
```

The hash count is asserted, not just printed: `reader.blob_hashes() == 1_000` after ten passes over all keys, and the `CS` stage hit counter is 10,000.

## Corruption and eager/lazy split

```text
cargo +1.98.1 test --locked -p riptide-pack
passed=26 failed=0 ignored=0
```

The reader test opens a structurally valid pack with a flipped blob byte: `open` succeeds, and the first lookup returns `PackLookupError::BlobHashMismatch { entry }`. Flipping the root byte makes `open` return `PackError::RootHashMismatch`. Existing `Pack::parse` remains eager and keeps its all-blobs-validated contract.

## Manifest and example

`pack-build --manifest manifest.json` writes the stable version/root/per-entry key/stage/length/hash JSON; the CLI test asserts the file. `cargo build -p riptide-pack --example lookup` compiles; it opens a pack with `PackReader`, takes `<stage> <key-hex>`, prints length/blob hash, and exits 1 on a named miss.

## Scope

`riptide-pack` library/CLI/example/tests only. No loader, GPU, network or game data. The existing `.hsh` version and format are unchanged; `blob_len` is a manifest field, not a wire change.
