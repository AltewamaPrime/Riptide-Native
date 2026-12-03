# The format-86 zero clear does not stop the removal; the dependent Dispatch is the cause

**Run 193, 2026-12-03.**

## The direct test: a valid host clear, zero content

The format-86 render target at `0xdaf7f0000` hosts as the named `86 → 28`
colour stand-in with a **valid host clear value**: host format 28, colour
zero. The console B5G5R5A1 clear colour is not a safe direct map to the host
R8G8B8A8 (BGR vs RGBA, 5-bit vs 8-bit), so **zero is the recorded content
deviation**. The RTV/SRV/UAV views stay hosted (no view skip), and the
explicit `ClearRenderTargetView` uses the host RTV.

```text
D3D12-RESOURCE flags 0xc00001 -> host 0x1 (console-only bits dropped)
D3D12-RESOURCE format 86 -> host 28 (console stand-in)
D3D12-RESOURCE format 86 target: host clear value zero (format 28) as the
named content deviation; the console clear colour is not mapped
D3D12-RESOURCE backing va=0xdaf7f0000 … host=0x1cc4e01b120
```

Run 193:

```text
presents=67  removed=1  skipped_views=6  skipped_draws=0
Game State: Game Init, Frame 0
removal 0x887A0005, reason 0x887A0001
```

The removal **persists** with a valid host clear, so the optimized clear
content is **not** the cause. The earlier inference from the absence of a
`ClearRenderTargetView` was not the removal cause; the zero-clear test
refutes it directly.

## The named state/descriptor: the submitted Dispatch

The last submitted list before the removal (`0x1c9c315aec0`, calls 966) has
the trace:

```text
SetDescriptorHeaps, WriteValue32, SetDescriptorHeaps, WriteValue64,
WriteValue64, WriteValue32, WaitValue64, SetComputeRootSignature,
BarrierGroup, SetComputeRootDescriptorTable, SetComputeRootDescriptorTable,
Dispatch, BarrierGroup, ClearRenderTargetView, …
```

The title's `SetPipelineState=0`; its 54 compute PSOs are created, but the
pipeline is bound through a console-only list slot the loader leaves
`Unknown`/`E_NOTIMPL`. The host `Dispatch` therefore executes with no bound
host PSO/state and removes the device. The clear content is not involved.

**Next gate:** the console compute-pipeline binding / `Dispatch` state (the
host PSO must be bound before `Dispatch`), not the format-86 clear. The zero
host clear stays as the named content deviation until the console colour can
be mapped safely.

## Clean reference state

`a1d3e20` (depth-53 only) has no removal: 63 presents, `skipped_views=6`,
`skipped_draws=0`, Game Init/Frame 0. The zero-clear code hosts the format-86
target but exposes the `Dispatch` removal; the clear-content deviation is now
recorded.

## Rules kept

- The zero host clear is a valid, named content deviation; the console clear
  colour was not converted or copied unsafely.
- No view skip for the format-86 RTV/SRV/UAV; the depth-53 dependent views
  remain null/counted.
- Identity, pack/profile, slot pin, allocator fix, flag-1 deviation, `#52`,
  colour twin, placed contents, `#344`, `#447` and the debug-layer gap
  unchanged.
- No draw or readback fabricated; `#88` stays open.
