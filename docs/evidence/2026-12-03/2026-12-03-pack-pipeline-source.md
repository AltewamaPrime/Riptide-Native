command: cargo test --locked -p riptide-render --test pso && cargo test --locked -p riptide-pack
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; offline; fake PipelineDevice; no GPU
result: pso suite 13 passed, 0 failed; pack suite passes (2 + 5 integration tests). The repeated-build test reports blob_hashes=2 after two builds, corruption test reports BlobHashMismatch only for the corrupt entry, and stage mismatch is rejected before any blob hash.

# Pack-backed PipelineSource (#365)

`crates/riptide-render/src/pso.rs` now exports:

- `PipelineSource::resolve(&mut self, &PipelineKey, Stage) -> Result<&[u8], SourceError>`;
- `PackSource::open(Vec<u8>)` over `riptide_pack::PackReader`;
- `build_and_create_from_source`, which resolves and validates before any device call.

`SourceError` distinguishes a pack miss/hash/root failure (`SourceError::Pack`) from
`StageMismatch`. `PackSource` keeps the reader's lazy verified set: repeated builds reuse
the verified blob and do not re-hash it.

```text
cargo test --locked -p riptide-render --test pso
running 13 tests
...
test result: ok. 13 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out

cargo test --locked -p riptide-pack
test result: ok. 2 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
...
test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

The synthetic pack uses separate Vs/Ps/Cs blobs. A corrupted Vs blob still opens
structurally and fails only when resolved; Ps and Cs resolve and count two hashes.
No loader, queue, D3D12, game binary or GPU path was touched.
