# Real list state/sync setters; the clear wall

**Run 114, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the 30,954,553-byte
minidump the title wrote was removed by `tools/run-bounded.ps1` and not uploaded.

## The setters

Reference: `victory-gpu/src/list.rs:2367-2440`, `draw.rs:1448-1463,1693-1696`,
`list.rs:1656-1687,2234-2256`.

- `IASetPrimitiveTopology` (console slot 20): the host list's
  `IASetPrimitiveTopology`. Console shapes 6 (triangle fan), 17 (rectangles),
  18 (line loop), 19 (quads) and 20 (quad strip) become a triangle list (4), as
  the reference; 1..5 pass through; anything else is `E_INVALIDARG`.
- `OMSetStencilRef` (slot 24): the host list's `OMSetStencilRef`.
- `BarrierGroup` (slot 146): one host UAV barrier (the reference emits a
  resource-less UAV barrier; the console group bytes are not decoded), count 0
  is a no-op.
- `SyncTopOfPipeX` / `SyncBottomOfPipeX` (slots 131/132): one host UAV barrier,
  with the flags/control/address/size logged.

### The newer list layout: slot 71 is a write, not a wait

The base reference puts `wait_value` at 71/72 and `ignored_state` at 73, but
`newer_slot(slot) = slot + 2` for slots ≥ 59 (`list.rs:2421-2429`). The title's
list is newer:

- slot 71 (`0x238`) = `WriteValue32`,
- slot 72 (`0x240`) = `WriteValue64`,
- slots 73/74 (`0x248/0x250`) = `WaitValue32`/`WaitValue64`.

The title's previous `List.Unknown` at `+0x4ed46a3` is `call [r10+0x238]` with
`(list, address, value, 0, 0)` — a bottom-of-pipe **write**, not a wait. Both
are implemented:

- writes are recorded on the list and applied at submit (after the host
  `ExecuteCommandLists`); an uncommitted address is named and skipped;
- waits are recorded and checked before submit: a 50 ms poll on the title's
  memory, then a named `E_FAIL` if still unmet.

Named deviation: a flag-1 write (GPU timestamp) stores the passed value (0),
not a GPU timestamp. The run's waits were met independently.

Tests: `list_state_and_barriers_reach_the_host`,
`a_bottom_of_pipe_write_is_applied_at_submit`,
`a_met_wait_passes_and_an_unmet_wait_is_named`; 215 loader tests, clippy clean.

## Run 114

```text
topo_missing=0  stencil_missing=0  barrier_missing=0  sync_missing=0
writes=16  WaitValue64 address=0xdd2b00000 comparison=7 reference=0x1 met=true
submits=4  presents=2  removed=0  draws=0
refused_unique=580  + #53 = 581  #52 accepted  pack loaded
EXCEPTION first=0  CPP-THROW=0  ENTRY FAULT=0  device removed=0
```

The state lines show `SyncBottomOfPipeX flags=0x700000 …`,
`SyncTopOfPipeX flags=0xc3c0 …`, `barrier group count=1`, writes at
`0xdd2b00008`/`0xdd2b0000c`, and the met wait at `0xdd2b00000`. None of the
five setters appears in `MISSING-D3D12` any more.

`D3D12-STREAM`: frame 1 `lists_frame=585 calls_frame=601`; frame 2
`lists_frame=40 calls_frame=52`; frame 3 `lists_frame=0 calls_frame=79`; all
`draws_frame=0`.

## New wall: `ClearRenderTargetView` (slot 52)

After the write/wait/barrier group and before `Close`, the direct-list loop
calls `[r14] → [rax+0x1a0]` at `+0x50a62d8` (return `+0x50a62de`). Slot 52 is
`clear_rtv` in the reference (`list.rs:2393`): the console
`ClearRenderTargetView(handle, color, count, rects)`. Our vtable has no slot
52, so it is `List.Unknown`:

```text
MISSING-D3D12 List.Unknown from game_scarlett_master.exe+0x50a62de -> E_NOTIMPL
```

It is a new wall **before any draw**. Per the rule it is named and not
implemented here: no batching, no widening. The next slice starts with this
clear; it is the clear the present-image work needs (the title's render target
is what the plane holds).

## What the run does now

The setters, writes and waits are real (16 writes, 4 met waits, UAV barriers);
the queue submits four times and presents twice with no device removal. The
title still records no `Draw*`/`Dispatch*` (`draws_frame=0`). The new clear
wall is the next call in the direct-list loop. The run ends with the recorded
no-identity crash path (`+0x3dda76b`, not chased) and its dump.

## Rules kept

- Only #53 translated; the 580 others are refused by name; no batch.
- `+0x3dda76b` recorded, not chased; no identity synthesized.
- Pack key unchanged; #52, the colour twin, placed contents and `#344`
  unchanged.
