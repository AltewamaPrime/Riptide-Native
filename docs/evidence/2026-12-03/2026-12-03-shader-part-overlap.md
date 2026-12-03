command: cargo test --locked -p riptide-shader
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; synthetic DXBC container; no title, no GPU
result: riptide-shader tests pass (182 passed, 2 ignored). A second part starting inside the first and a duplicate offset both return `ShaderError::Malformed("overlapping parts")`; part order is unchanged for valid containers.

# Native DXBC part overlap rejection (#593)

`Container::parse` tracks each `[part header, part end)` range and rejects any overlap or duplicate offset with the named malformed error before exposing the part list.
