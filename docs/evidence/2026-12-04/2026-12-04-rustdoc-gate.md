command: RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; no GPU; no title
result: The workspace documents with warnings denied; six public docs that linked private items in riptide-shader now use code spans, and CI runs the gate.
title: Workspace rustdoc gate (#575)

# Workspace rustdoc gate (#575)

`RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps` failed before the
fix on six public items in `riptide-shader` that linked private ones:
`VIEW_LIMIT` (twice), `RAW_VIEWS` (twice), `DEPTH_BEFORE_SHADER`, and
`Tracer::lane_copies`. The links are plain code spans now; the gate is a Linux CI step.

```text
$ RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps
 Documenting riptide-shader v0.0.0
 Documenting riptide-render v0.0.0
 Documenting riptide-loader v0.0.0
 Documenting riptide-cmd v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.30s
doc_exit=0
```

`riptide-loader` documents on Linux too, so the gate covers the whole workspace.

Re-verified after merging `upstream/master` (`9fc27dc`): the workspace still
documents with warnings denied and `riptide-shader` reports 183 passed, 2 ignored.
