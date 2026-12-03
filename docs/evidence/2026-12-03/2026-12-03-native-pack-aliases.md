command: cargo test --locked -p riptide-render --test native_pack
date: 2026-12-03
host: WSL/Linux; synthetic input files; no title, no GPU
result: 2 integration tests pass. Single input==output, merge output==existing, and merge output==container exit 2 before reading/translating, and the input bytes are unchanged.

# native_pack alias rejection (#594)

`native_pack` canonicalizes input/output paths and rejects aliases before translation or writing:

- `<input> <output>` where both resolve to the same file;
- `--merge <out> <existing>` where out resolves to existing;
- `--merge <out> <existing> <container>...` where out resolves to any container.

The binary tests use temporary files and assert exit 2 plus byte-identical inputs.
