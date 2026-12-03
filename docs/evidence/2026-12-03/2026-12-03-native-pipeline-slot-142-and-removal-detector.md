# Console pipeline setter is slot 142; a host PSO never reaches a list; the removal is a CPU-side INVALID_CALL

**Runs 197-211, 2026-12-03.**

## The pipeline slot

Disassembling the title's state block (`+0x322e9`) and the wrapper at `+0x329a7` fixes the
slots the earlier slices guessed:

- `+0x32321` (`[rax+0x160]`, slot 44) is **not** `SetPipelineState`: it is called in a
  loop with `(index, pointer)` (the state block's per-element setter), and every observed
  call has `pso=0x0`, `b=<stack>`, `c=<stack return>`. Mapping it to `list_pipeline` was
  wrong; it is now a probe.
- `+0x329a7` loads `rdx=[ctx+0x12360]` (the title's current pipeline pointer), compares it
  with the last one, and calls `[obj+0x470]` (**slot 142**) with that pointer. Slot 142 is
  the console pipeline setter.
- Every observed slot 142 call carries `a=0xffffffffffffffff` (the null/unbind sentinel):
  the title never binds a real pipeline in this run. `b=c=0`.

The reported `Dispatch` caller is `game_scarlett_master.exe+0x1236d2` (through the helper
at `+0x56a20`), with `x=5 y=5 z=0x21`, and **no** pipeline setter before it in the list.

## No host PSO ever reaches a list

All 690 console-slot probe calls in run 195 were checked against the 156 host PSO objects
(`register_pso` / `create_*_pipeline_state_x` keys): **zero arguments match**. Run 197 traced
every call site of the pipeline handlers:

```text
D3D12-LIST pipeline this=... pso=0x0 b=0x... c=0x... from=game_scarlett_master.exe+0x32327   x73
```

All 73 are slot 44 (`+0x32327` is the return after `[rax+0x160]`), none is slot 25, and none
carries a registered PSO. The title's own bank entries at slots 47/70 are title wrappers
(`0x211f...`, `0x2151...`), not host PSOs; their first words contain no PSO-table key.
Slot 142's pointer is `-1`. Therefore there is **no wrapper->host PSO mapping to bind**: the
host `Dispatch` guard (bind only a registered compute PSO) stays correct and fails by name.

## The removal: DXGI_ERROR_INVALID_CALL, first observed at a view create

With `RIPTIDE_DEVICE_REMOVED_PROBE=1` the device's own reason is queried before and after
every host view call:

```text
D3D12-VIEW before Device.CreateShaderResourceView tid=14748 ...      (reason S_OK)
DEBUG-STRING code=0x40010006 "D3D12: Removing Device."
DEVICE-REMOVED first=true label=Device.CreateShaderResourceView tid=14748 reason=0x887a0001 (DXGI_ERROR_INVALID_CALL)
```

The first host command that observes the removal is `Device.CreateShaderResourceView`
(host slot 18), on the same thread whose before-probe read `S_OK`. `Present` then fails with
`0x887a0005` and reason `0x887a0001`.

The removal point moves with instrumentation, so the view is a **detector**, not a stable
descriptor bug (all of these are 1 run each, default build):

| Run | Change | Presents before removal |
|---|---|---|
| 195 | none | 68 |
| 202 | leak released host resources | 74 |
| 203 | leak every host object | 75 |
| 204 | skip the format-86 SRV | 97 |
| 205 | wait for the queue fence after every submit (158 waits) | 74 |
| 206 | skip host `ClearRenderTargetView` | 68 |
| 207 | skip the present copy/readback | 139 |
| 209 | none (tid bracket) | 87 |
| 211 | pass the full 8-word SRV desc (format rewritten only) | 0 (early buffer SRV) |

Two facts constrain the cause:

- The resource leak (202) and the host-object leak (203) do **not** stop it, so it is not a
  use-after-free of a released resource or heap.
- The queue-fence wait after every `ExecuteCommandLists` (205) completes without a removal,
  and the present pipeline's own fence also completes (`present copy: device removed` never
  appears in 205/206/207). So the submitted GPU lists and the present copy executed; the
  invalid call is **CPU-side**, not a GPU fault in a submitted list.

The descriptor is not reproducer-stable: an identical `[format, TEXTURE2D, 0x1688, 0, 0, 1]`
SRV succeeds at `+0x5061` and the format-86 stand-in SRV fails later; zeroing the tail or
copying the full 8 words only moves the first observed removal (run 210/211). The next
instrument must therefore name the **CPU call that removes the device**, not the view that
reports it: bracket the remaining host calls (resource create, descriptor-heap writes, list
reset, submit, present) with the same before/after `GetDeviceRemovedReason`, per thread, and
keep the first `S_OK -> INVALID_CALL` transition.

## Rules kept

- No host PSO is fabricated: slot 142 receives `-1`, and no list argument matches the live
  PSO table.
- Slot 44 is no longer mislabelled `SetPipelineState`; slots 44/126/142 probe arguments and
  match any pointer field against the registered PSOs, commit-checked (`desc_readable`).
- The zero clear content deviation, identity, pack/profile, slot pin, allocator fix, flag-1
  deviation, `#52`, colour twin, placed contents, `#344`, `#447` and the debug-layer gap are
  unchanged.
- Diagnostics are env-gated (`RIPTIDE_DEVICE_REMOVED_PROBE`, `RIPTIDE_SKIP_*`,
  `RIPTIDE_LEAK_HOST_OBJECTS`, `RIPTIDE_RETIRE_RESOURCES`, `RIPTIDE_WAIT_SUBMIT`,
  `RIPTIDE_FIX_SRV_DESC`); the default behaviour is unchanged.
- `#88` stays open: no draw, no bound-PSO Dispatch, no RT-87 pixels.
