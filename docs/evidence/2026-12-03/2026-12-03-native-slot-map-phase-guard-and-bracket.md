# Console slot map corrected; phase guard not reached; per-call bracket names the SRV

**Runs 197-213, 2026-12-03.** Supersedes the slot-142 premise in
`2026-12-03-native-pipeline-slot-142-and-removal-detector.md`.

## The console slot map (reference)

`mandy/d3d12/crates/leonida-gpu/src/list.rs` fixes the slots the earlier slice
misread:

| Slot | Offset | Reference | Consequence |
|---|---|---|---|
| 25 | `0xc8` | `set_pipeline` (`list.rs:2842`) | the only console `SetPipelineState` |
| 44 | `0x160` | `state::graphics_view` SRV (`list.rs:2856`) | per-element view setter; **not** a pipeline |
| 47 | `0x178` | `state::index_buffer` (`list.rs:2859`) | the "bank" pointer is the index-buffer view |
| 70 | `0x230` | newer-list `write64`/depth-bounds region (`list.rs:2898`) | not a pipeline |
| 75 | `0x258` | newer-list slot (`list.rs:2898`, `newer_slot`) | not a pipeline |
| 142 | `0x470` | `OMSetSampleMaskX` / ignored state (`list.rs:2144-2159`, `2904-2908`) | **not** a pipeline; must not fail |

Slot 142 now maps to `list_ignored_state` (logs, returns S_OK). Slot 25 keeps
`list_pipeline`; on an unregistered pointer it reads only a commit-checked first
16 words and accepts the mapping only when exactly one word is a registered host
PSO. Zero or several fail by name.

## Slot 25 is never called in this slice

The state flush at `+0x32781` skips `[rax+0xc8]` when `[rax+0x38]` is null
(`test rdx,rdx; je +0x327bc`), and every pipeline-handler call in runs 195-197 is
the slot-44 SRV path (`from=game_scarlett_master.exe+0x32327`). With
`RIPTIDE_LIST_TRACE=1`, run 213 records **0** `D3D12-LIST pipeline` calls. The
title has no pipeline to bind at Game Init, so there is nothing to map yet.

## The phase guard at 0x31d50 is not reached

`RIPTIDE_PHASE_PROBE=1` installs the same `int3`/single-step hook the filter
probes use at `game_scarlett_master.exe+0x31d50` (function entry; `rcx` object,
`rdx` low byte `sil`, mode byte `[rcx+0x30]`). Run 213:

```text
HOOK installed filter-register,filter,phase-guard ... phase_probe=true
HOOK filter-register ... (1047 hits)
PHASE-GUARD hits=0
```

The filter hooks fire, so the hook mechanism works; the phase guard itself is
never executed before the removal. The menu/phase path is therefore behind the
removal, not reachable in this run.

## Per-call bracket (fake-host tested)

`bracket_call` reads `GetDeviceRemovedReason` before and after one host call on
the same thread and reports `S_OK -> failure` as the transition. An after-only
read cannot be a transition. The table-driven test
`the_bracket_names_the_call_that_flips_the_reason` uses a fake host whose slot 37
returns a scripted reason and flips it on call N for N = 1..=5; it is red for any
after-only or before-less probe. 227 loader tests pass.

Live bracket sites: `Device.CreateShaderResourceView`,
`Device.CreateConstantBufferView`, `List.Reset`
(allocator and list), `Queue.ExecuteCommandLists`, `Queue.PresentX`.

Run 213 first transition:

```text
D3D12-VIEW desc Device.CreateShaderResourceView resource=... resource_format=0x1c
  title_format=0x56 host_format=0x1c
  words=[0000001c, 00000004, 00001688, 00000000, 00000000, 00000001]
  raw=[00000056, 00000004, 00001688, 00000000, 00000000, 00000001, 00000000, 00000000]
DEVICE-REMOVED-TRANSITION first=true label=Device.CreateShaderResourceView
  tid=1932 before=0x00000000 after=0x887a0001 (DXGI_ERROR_INVALID_CALL)
```

The call is the SRV on the format-86 stand-in (host format 28, TEXTURE2D). The
state it hands the host is the **6-word rewritten copy** (`host_words`): when the
format word changes, `create_view_impl` passes `[u32; 6]`, while a PC TEXTURE2D
SRV description is seven words (MostDetailedMip, MipLevels, PlaneSlice,
ResourceMinLODClamp). The seventh word is read past the array. This is the exact
state the bracket names; it is recorded, not fixed, in this slice.

## Rules kept

- Slot probes still read only commit-checked pointers; no blind title read.
- Slot 142 is ignored (S_OK) per the reference; slot 44 is no longer called a
  pipeline.
- `#88` stays open: slot 25 has 0 calls, 0 `Draw*`, 0 RT-87 pixels, and the
  removal remains.
- The zero-clear deviation, identity, pack/profile, slot pin, allocator fix,
  flag-1 deviation, `#52`, colour twin, placed contents, `#344`, `#447` and the
  debug-layer gap are unchanged.
