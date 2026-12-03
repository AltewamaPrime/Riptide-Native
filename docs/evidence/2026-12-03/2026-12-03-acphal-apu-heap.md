# AcpHal/xapu: the APU heap and the connection handle are real; the DSP is the next slice

**Runs:** 96–100, 2026-12-03.
**Command:**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-100-apu-repeat -RealDevice
```

Logs: `%TEMP%\opencode\riptide-probe-96-apu-heap` … `riptide-probe-100-apu-repeat`.
No dump retained; no upload.

## What the reference does

`victory-hle/src/modules/audio.rs` (the `acphal.dll` module):

- `ApuCreateHeap(cached, non_cached)` (`:142-154`) seeds a 32-bit device-address free
  list and records the sizes; `ApuAlloc` (`:193-214`) returns zeroed host memory
  plus its device address; `ApuFree`, `ApuMapApuAddress`, `ApuMapVirtualAddress`
  and `ApuIsVirtualAddressValid` (`:216-227`) round-trip the pair.
- `AcpHalAllocateShapeContexts` (`:246-278`) allocates the six SHAPE context
  arrays from that heap; `AcpHalReleaseShapeContexts` (`:280-289`) frees them.
- `AcpHalCreate` (`:914-931`) makes the coprocessor object whose first vtable
  slot is `connect`; `submit` acknowledges commands and posts a
  `COMMAND_COMPLETED` message when the title registered for it.

`victory-hle/src/modules/apu.rs` (the `xapu.dll` module):

- `XApuConnect` (`:146-225`) allocates the title's packet/output memory and
  returns a `Connection` handle; `XApuEnqueueCommand` (`:241-321`) queues a
  result per command; `XApuGetResultCount`/`XApuDequeueResult` (`:374-402`)
  drain it. `PROCESS` is the Opus decode, which this port does **not** fake.

## Implemented

`crates/riptide-loader/src/hle/acphal.rs`:

- The APU heap (`ApuCreateHeap`, `ApuAlloc`, `ApuFree`, `ApuMapApuAddress`,
  `ApuMapVirtualAddress`, `ApuIsVirtualAddressValid`), first-fit in 32-bit
  device addresses starting at `0x10000`, zeroed host blocks.
- `AcpHalAllocateShapeContexts`/`AcpHalReleaseShapeContexts`: real arrays from
  the heap (run 100: XMA count 350, APU `0x10000`).
- `AcpHalCreate`: a real `Acp` object with a six-slot vtable (`connect`,
  `disconnect`, `submit`, `pop_message`, `message_count`, `release`). `submit`
  acknowledges control commands, sets the notification word through the APU
  map, and posts `COMMAND_COMPLETED` when registered. XMA/SHAPE processing is
  not emulated; the log names it.

`crates/riptide-loader/src/hle/xapu.rs`:

- `XApuConnect`/`XApuDisconnect`: a real `Connection` with the requested
  memory, event (when `RESULT_EVENT` is set) and a result queue.
- `XApuEnqueueCommand`/`XApuGetResultCount`/`XApuDequeueResult`: the real
  command/result ABI. `ACTIVATE`/`DEACTIVATE`/`RESET`/`NOTIFY` produce control
  results; `PROCESS` returns a named `E_NOTIMPL` (Opus/XMA decode is the
  separate playback slice).

Claims added in `bind.rs` for all ten exports; the HLE module registers
`acphal.dll` and `xapu.dll`.

## Tests (200 loader tests pass, clippy clean)

- `apu_create_heap_rejects_zero_and_succeeds_once`
- `apu_alloc_round_trips_host_and_device_addresses`
- `apu_alloc_rejects_bad_arguments`
- `two_allocations_get_distinct_device_addresses`
- `shape_contexts_allocate_from_the_apu_heap_and_release`
- `acp_object_connects_and_completes_a_registered_command`
- `xapu_connect_returns_a_real_connection_and_memory`
- `xapu_connect_rejects_bad_input_and_non_decode`
- `xapu_connect_creates_the_result_event_when_asked`
- `an_activate_result_round_trips_and_process_is_a_named_failure`

## Runs

Run 96 (heap only): `ApuCreateHeap` served, then `AcpHalAllocateShapeContexts`
missing → same `+0x43ad94e`.

Run 97: shape contexts served, then `AcpHalCreate` missing.

Run 98: Acp create/connect/submit served, `XApuConnect` served, then
`XApuGetResultCount` missing.

Run 100 (final):

```text
D3D12-APU heap created cached=477102080 non_cached=2256384
D3D12-APU shape contexts counts=[0,0,0,0,350,0] ... apu=[0,0,0,0,65536,0]
D3D12-APU alloc host=... apu=0x15800 size=2240000 align=2048
D3D12-ACP create object ... connect commands=4096 messages=4096
D3D12-ACP submit command=2 ...
D3D12-XAPU connect input process=1 streams=256 commands_per_stream=2 memory=1064960 ...
no MISSING-CALL for Apu/AcP/XApu
pso=53 removed=0 refused=0 deviation=1
```

The APU heap and the handle the title passes back are real. `PROCESS` is a
named `E_NOTIMPL`, not silent audio.

## The `+0x43ad94e` breakpoint is now the DSP, not the APU

The same assert address is reached from the audio DSP path:

```text
MISSING-CALL chad.dll!XDspConnectWithMaximumStreamLimit from game_scarlett_master.exe+0x5b52633
BREAKPOINT rip=... game_scarlett_master.exe+0x43ad94e
```

The reference implements `chad.dll` in `victory-hle/src/modules/dsp.rs`
(`XDspConnectWithMaximumStreamLimit` `:100`, `XDspActivate` `:157`,
`XDspSubmitCommand` `:234`, convolve streams). That is a separate audio slice
and remains a **named failure** here; it is not faked. The APU-specific breakpoint
chain is gone (no APU/AcP/XApu missing calls), but the shared assert is still
hit by the DSP init.

## Open records

- The colour twin for a UAV write to a depth target is still unimplemented.
- Placed-resource contents remain unfilled until first use.
- `#344 pitch_texels` stays queued; no `xg.rs` change until the title call site
  is checked.
- Next audio slice: `chad.dll` DSP (`XDspConnectWithMaximumStreamLimit` /
  `XDspSubmitCommand`); playback/decode remains unimplemented by design.
