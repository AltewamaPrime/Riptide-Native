# #88 draw gate: the slots are right, the title submits no draw list

**Run 159, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the minidumps were
removed and not uploaded.

## The draw slots are correct

The live `ID3D12GraphicsCommandList` vtable (read through the `windows` crate on
the real device) has:

```text
DrawInstanced = 12
DrawIndexedInstanced = 13
Dispatch = 14
ClearDepthStencilView = 47
ClearRenderTargetView = 48
```

The loader's list table maps the same 12/13/14 (and 15/16/17 for the copies).
The title's own call sites use the same slots:

```text
0x31ddf: call qword ptr [rax + 0x68]   ; DrawIndexedInstanced (13)
0x31e17: call qword ptr [rax + 0x60]   ; DrawInstanced (12)
0x31e24: call qword ptr [rax + 0x68]   ; DrawIndexedInstanced (13)
```

A `.text` scan finds 3141 slot-12, 1305 slot-13 and 1419 slot-14 call sites.
The draw slots are pinned in `the_pc_list_clear_and_query_slots_are_the_sdk_order`.

## The title does not reach them

Run 159: `draws=0 dispatches=0 copies=0`; the 51-call graphics list contains

```text
SetDescriptorHeaps, WriteValue32, SetDescriptorHeaps, WriteValue64,
WriteValue32, WaitValue64, SyncTopOfPipeX, BarrierGroup,
ClearRenderTargetView, IASetPrimitiveTopology, …, SetGraphicsRootSignature, …,
OMSetStencilRef, OMSetBlendFactor, BarrierGroup, … RSSetScissorRects,
RSSetViewports, …, SetGraphicsRootDescriptorTable, …
```

— the full **state** for a draw, including (through the `Unknown` slots)
`IASetIndexBuffer` (47), `IASetVertexBuffers` (48) and `OMSetRenderTargets` (50),
but **no `DrawInstanced`, `DrawIndexedInstanced`, `Dispatch`, `Copy*` or
`SetPipelineState`**. The title creates 625 lists but submits only the
clear/present lists (1, 1, 1, 2 lists per submit); the draw lists are created and
closed, not submitted.

## The named gate

The draw helper at `0x31d50` calls slots 13/12 only when

```text
byte [rbx + 0x30] == 2      ; the render-context mode
[rbx + 0x20] != 0           ; the command list
```

and its caller at `0x1339xxx` skips the helper when `sil == 3`
(`cmp sil, 3; je …`). The current frame takes the state/clear path, not that
branch. This is a **title-side render phase**, not a loader slot: the slots are
right and the handlers are reachable, but the title never issues the call.

The other gate is the pipeline: the run records **612/613 shader preparations as
`E_FAIL`** (console-only shaders not in the pack) and **1/54 PSOs translated**,
and the submitted lists contain **no `SetPipelineState`**. The menu's
pipelines/shader containers are not in the translation pack, so the title has no
valid PSO to draw with. That is the pack rule (only #53), not a fabricated draw.

## What was not done

No draw/dispatch/copy recording was written. The title does not call the slots
and the handlers return by name; recording a draw now would be a fabricated
frame. #88 stays open behind the pipeline/phase gate.

## Next

1. Translate the menu's graphics/compute pipelines (or prove the title is still
   in a loading/clear phase) and re-check whether `SetPipelineState` and a
   `Draw*` appear in a submitted list.
2. Once a draw is submitted, implement slot 12/13/14 recording
   (`DrawInstanced`, `DrawIndexedInstanced`, `Dispatch`), then the readback:
   non-zero RT pixels and a PSNR/known-pattern match, with no device removal.

## Rules kept

- The pack is unchanged (only #53); a mismatched pack is refused by name.
- The slot pin, the shared-allocator fix, the flag-1 write timestamp deviation,
  #52, the colour twin, placed contents and `#344` are unchanged.
- `+0x3dda76b` is recorded, not chased.
- Environment gaps: D3D12 debug layer unavailable (`0x887A002D`); `#447` and the
  `frame_compare_cli` python alias remain recorded.
