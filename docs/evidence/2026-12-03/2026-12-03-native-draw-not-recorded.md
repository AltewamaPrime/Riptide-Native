# The title records no draw list; the gate is before recording

**Run 171, 2026-12-03.** Release pack `riptide-native-ui-release.hsh` (profile
matched), `RIPTIDE_LIST_TRACE=1`.

## The 625 lists are setter-only

Every list close now reports whether its trace contains `SetPipelineState` or a
`Draw*`:

```text
draw-capable=0   draws=0   setpipeline=0   presents=2   removed=0
```

None of the 625 created/closed lists contains a draw or a pipeline set. The
submitted lists are the clear/present ones (submits 1-4, calls 728/732). The
draw is not in a list that is merely not submitted — it is not recorded at all.

## The title is still initializing

The tail of the run is still creating compute pipelines: hundreds of
`SHADER-PREPARE … (Cs) … is not in the pack -> E_FAIL`, a final
`D3D12-DEVICE unknown` batch, the breakpad dump and the `submit.backtrace.io`
attempt. The run ends there; no `SetPipelineState` or `Draw*` is reached.

The 102 graphics PSOs from run 170 are real, but the title does not use them in
these frames. The gate is the title's render phase — either the slot-57 preload
PSO (still `E_NOTIMPL`) or the initialization that the failing compute shaders
hold up — not the queue submission.

## What is not done

No draw, `SetPipelineState`, RT readback or PSNR. The 388-byte register state
was not guessed and the 612 compute shaders were not batched.

## Next

1. Implement the slot-57 preload PSO if it duplicates a stream pipeline: map the
   preload's root signature/input layout/state to the written stream's pipeline
   (the same 512-byte shader pair may correspond to one of the 102 created
   PSOs). Do not decode the 388-byte PM4 block.
2. Or find the title's init/draw phase: the 600+ compute `Cs` misses and the
   breakpad exit are the current stopping point; the draw may need those
   compute pipelines (not batched here).
3. Re-run for `SetPipelineState` + `Draw*`, RT-87 non-zero and PSNR.

## Rules kept

- Release pack, profile-matched; #53 unchanged; #88 open.
- Slot pin, allocator fix, flag-1 deviation, `#52`, colour twin, placed contents,
  `#344`, `#447` and the debug-layer gap unchanged.
- `+0x3dda76b` recorded, not chased.
