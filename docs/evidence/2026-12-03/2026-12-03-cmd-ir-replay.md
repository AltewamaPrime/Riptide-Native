command: cargo test --locked -p riptide-cmd && cargo clippy --locked -p riptide-cmd --all-targets -- -D warnings
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; synthetic pack; no title, no GPU
result: 5 tests pass. The valid IR records a RENDER_TARGET -> PIXEL_SHADER_RESOURCE barrier, Use id 1, DrawIndexed id 2, then Submit 99 in exact order; duplicate, truncated and missing-pack cases fail without host calls.

# Native command IR replay preflight (#421)

`crates/riptide-cmd` adds a fixed-header, fixed-entry indexed-draw IR. Each entry has a stable ID; duplicate IDs and truncated lengths are named parse errors. Replay resolves every draw shader key through `PackReader` before any host call, runs resource uses through `riptide_render::barrier::StateTracker`, and emits barriers/use/draw/submit to a `Sink`.

```text
cargo test -p riptide-cmd
5 passed

cargo clippy -p riptide-cmd --all-targets -- -D warnings
Finished
```

Recorded valid sequence:

```text
Barrier Transition { resource: 7, subresource: 0, RENDER_TARGET -> PIXEL_SHADER_RESOURCE }
UseResource { id: 1, resource: 7 }
DrawIndexed { id: 2, index_count: 3, instance_count: 1, start_index: 4, base_vertex: -2 }
Submit(99)
```

The crate is offline and does not submit, record D3D12, or touch the loader.
