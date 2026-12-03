# Real queue submits and a real swapchain present

**Run 113, 2026-12-03.** Pack `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`). No game data in the repository; the 31,000,379-byte
minidump the title wrote was removed by `tools/run-bounded.ps1` and not uploaded.

## `Queue.ExecuteCommandListsX` / `Queue.ExecuteCommandLists`

Reference: `victory-gpu/src/queue.rs:593-673` maps the console lists to the host
lists and runs `host.execute(&host_lists)`; `execute_x` is the same
(`queue.rs:720-722`). The title's call site `+0x248268f` is the helper at
`+0x2482660`: `count=1`, the list from a table indexed by `dl`, the token in
`r9`, flags 0, `call [queue+0x118]`.

Implementation (`d3d12_xs.rs`):

- `execute_lists` walks the console list pointers, requires each to be one of
  our live `ListObject`s, a non-null host list, and `closed` (set after a
  successful host `Close`, cleared on `Reset`), then calls host queue slot 10
  `ExecuteCommandLists` with the host list array.
- A foreign pointer, an unclosed list, a list with no host list, a null queue,
  or a null array with `count > 0` is refused by name; the host is never called
  with a partial array.
- Both the standard and `X` methods use it; the `E_NOTIMPL` note is gone.
- Test `a_submit_runs_only_closed_known_lists`: the fake host queue receives the
  host list; foreign and unclosed pointers are refused and nothing is
  submitted.

## `Queue.PresentX`

Reference: `queue.rs:929-1097` presents the first plane's first resource in the
host window; the console plane prefix is `{ token, count, resources }`
(`queue.rs:675-681`).

Implementation:

- The queue must be DIRECT (`kind == 0`); a non-direct queue fails by name.
- The first present creates a hidden top-level `STATIC` window and a real
  `riptide_render::Swapchain` (256x256, `DXGI_FORMAT_R8G8B8A8_UNORM`, 2 buffers,
  flip-discard) from the host device and the title's DIRECT queue.
- Every present calls `IDXGISwapChain::Present(1, 0)` and returns the real DXGI
  status; no fake `S_OK`. A missing host queue/device, a swapchain creation
  failure, and a non-DIRECT queue fail by name.
- The title's plane prefix is logged (`token`, `planes`, `resources`, first
  resource). **Named deviations:** the swapchain back buffer is not cleared yet,
  and the title's plane resource is not copied into it; the first present is a
  real submission of an uncleared buffer, not the title's image.
- The present state is thread-local; the swapchain drops before its window.

## Run 113

```text
exec_missing=0  present_missing=0
submits=4  lists=1+1+1+2 (5)  queue_kind=0 (DIRECT)
presents=2  swapchain=1  index=0/1  status=0x00000000
pso=54  translated=1  registered=1  removed=0
refused_unique=642  + #53 = 643  #52 accepted  pack loaded
draws=0  dispatches=0  copies=0
EXCEPTION first=0  CPP-THROW=0  ENTRY FAULT=0  device removed=0
```

The title does **not** submit all 625 created lists: it creates/closes 585
compute lists in frame 1 and 40 more in frame 2 (625 total), and submits 5 lists
through four `ExecuteCommandListsX` calls (the helper is one list per call, plus
one `count=2`). The queue executed every list the title submitted, with no
device removal. The 625 are the created/closed pool, not a submitted batch.
(This corrects the earlier “the queue executes the 625” phrasing.)

`D3D12-STREAM`: frame 1 `lists_frame=585 calls_frame=602`; frame 2
`lists_frame=40 calls_frame=52`; frame 3 `lists_frame=0 calls_frame=78`; all
`draws_frame=0`.

## `+0x3dda76b` remains

The breakpoint is still there (line 7144) after both real submits and the real
present, and the title continues past it (present 2 at line 7511 is after it).
It is the title's own no-identity path: the object carries
`guid=00000000-0000-0000-0000-000000000000` and the crash-context text
(`…arams\0content\0"doub…` at `rsi+0x2e`); the context has `TitleID: unknown`,
empty `xbox.id` and `xbox.family`, `xbox.os.version: 0.0.0.0`; the `strncmp` key
chain fails. The title writes a 31,000,379-byte minidump (payload 31,006,883) and
tries `submit.backtrace.io` (`ERROR_WINHTTP_NAME_NOT_RESOLVED`, 12007). Per the
rule, this is recorded, not chased: no identity is synthesized and the
obfuscated constants are not decoded.

## What gates the first draw

No `Draw*` or `Dispatch*` is recorded after either present (`draws_frame=0`; no
`MISSING-D3D12 List.Draw*`). It is not a missing resource (`D3D12-RESOURCE …
refused=0`), a missing PSO/root signature (`pso=54`, root signatures
`host_hr=0`), or a query (none missing). The title is still in its load/PSO
phase: after the second present it is still creating resources and
`SHADER-PREPARE` native containers, and the no-identity crash path writes the
dump and ends the run before a draw.

The only D3D12 calls still failing in the direct-list path are the list
**state/sync** methods:

- `IASetPrimitiveTopology` (console slot 20; `missing_list!`),
- `OMSetStencilRef` (slot 24),
- `BarrierGroup` (slot 146),
- `SyncTopOfPipeX` / `SyncBottomOfPipeX` (slots 131/132),
- console slot 71, `WaitValue` (reference `list.rs:2399`; our vtable has no slot
  71, so it is `List.Unknown`).

They are void at the observed call sites, so they do not stop the draw
synchronously; they are the next HLE gap to clear (the reference has real
`topology`, `stencil_ref`, `barrier_groups`, `sync`, `wait_value`). The draw
gate is the **title's load condition**: the no-identity crash path ends the run
before the load reaches a draw. A blank present with 0 draws is the milestone,
not a frame.

## Rules kept

- Only #53 is translated; the 642 others are refused by name; no batch.
- `+0x3dda76b` is recorded, not chased; no identity synthesized.
- Pack key unchanged (this change is in the loader, not the translator source).
- #52, the colour twin, placed contents and `#344` unchanged.
