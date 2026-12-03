# The graphics PSO is created on the device; the draw is the next gate

**Runs 166-170, 2026-12-03.**

## The key mismatch was the profile

`translation_fingerprint` includes `cfg!(debug_assertions)`. The pack tool was
built with plain `cargo run` (**debug**); the loader is built by
`tools/run-bounded.ps1` with `cargo build --release -p riptide-loader --example
run` (**release**). The #53 release pack hit; the UI entries built debug missed.

The side-by-side log (`RIPTIDE_KEY_LOG=1` at runtime, always at build):

```text
build   stage=Vs key=33bfc6ec… debug_assertions=false fp=3030… fp_len=855 flags=… flags_len=880
runtime stage=Vs key=33bfc6ec… debug_assertions=false fp=3030… fp_len=855 flags=… flags_len=880
build   stage=Ps key=bc7911f9… debug_assertions=false
runtime stage=Ps key=bc7911f9… debug_assertions=false
```

The exact runtime pair (`33bfc6ec…`/`bc7911f9…`) now hits the release pack.
Decision: the pack is built with the **same profile and revision** as the
runtime (`cargo run --release …`); do not serve a debug pack to the release
loader.

## The root-signature flag

`CreateGraphicsPipelineState` initially returned `E_INVALIDARG (0x80070057)`.
The graphics root signature had flags `0x0c00` (directly indexed CBV/SRV/UAV and
sampler heaps) but not `ALLOW_INPUT_ASSEMBLER_INPUT_LAYOUT (0x1)`, which a
graphics PSO with an input layout requires. With `0x0c01` the PSO is created.

## Result (run 170)

```text
D3D12-PSO graphics object=0x299fbbe5ef0 root=0x2995cb1ab70 vs=3532 ps=3829 rtv=87 targets=1 topology=Triangle
… 102 objects, failed=0
presents=2 removed=0
```

The graphics PSO adapter, combined VS/PS root signature, format 87
(`B8G8R8A8_UNORM`, no stand-in), and the exact pair in the release pack are all
in place.

## The draw is not submitted yet

`SetPipelineState=0`, `Draw=0` in the captured run. The 625 lists are
created/closed; only the clear/present lists are submitted (submits 1-4,
calls 607/728/732). The title creates the UI PSOs but does not set/draw in these
frames. The draw submission (or the slot-57 preload PSO) is the next gate.

## Rules kept

- The pack is additive; #53 unchanged; the release profile is now explicit.
- #88 stays open until the draw executes.
- The slot pin, allocator fix, flag-1 deviation, `#52`, colour twin, placed
  contents, `#344`, `#447` and the debug-layer gap are unchanged.
- `+0x3dda76b` is recorded, not chased.
