# chad.dll DSP: the control path is real; `+0x43ad94e` clears

**Run:** 101, 2026-12-03.
**Command:**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-101-dsp -RealDevice
```

Log: `%TEMP%\opencode\riptide-probe-101-dsp\stderr.log`.
No dump retained; no upload.

## Separate from the APU

This slice is `chad.dll` only. The APU evidence (`acphal`/`xapu`) is unchanged:
`apu_missing=0` must stay true. The `+0x43ad94e` assert now clears because the
**DSP calls stop being misses**, not because a stub returned `S_OK`.

## Reference

`victory-hle/src/modules/dsp.rs:1-268` (public-v082): a real `Dsp` with
`max_streams`/`active`, a `StreamDesc`, a `Status { submitted, completed,
reserved, result }`, a `Stream` with a `Status` box, and a `Command
{ gains, input, output, reserved }`. `XDspConnectWithMaximumStreamLimit`
validates `base`/`base_length`/`ir_seconds`/`max_streams`/`max_channels`;
`XDspActivate` validates the descriptor and hands back the status block;
`XDspSubmitCommand` completes the command at once (status/ticket) and zeroes an
output block when no convolver exists. Only the mono 1024-frame convolution is
computed in the reference; everything else is silence.

## Implemented

`crates/riptide-loader/src/hle/dsp.rs`:

- `XDspConnectWithMaximumStreamLimit`: real `Dsp` object, reference validation.
- `XDspDisconnect`, `XDspActivate`, `XDspDeactivate`: real `Stream`/`Status`
  objects, the reference descriptor rules and active-stream limit.
- `XDspSubmitCommand`: real status update (`submitted`/`completed`/`result`) and
  ticket; the output block is zeroed. The **convolution is not computed**; the
  log names it (`convolution not computed; playback is a separate slice`).
  This is not a fake `S_OK`: the status/ticket round-trip is the real control
  result.

Module `chad.dll` registered in `hle/mod.rs`; five claims in `bind.rs`.

## Tests (202 loader tests, clippy clean)

- `dsp_connect_activate_submit_round_trips`: base 0x10000, activate, submit,
  ticket/status match, output silence, deactivate, disconnect.
- `dsp_rejects_bad_arguments`: null base, short base, null disconnect, stereo
  option on a mono convolution, null deactivate.

## Run 101

```text
D12-DSP connect base=0x1571746efc0 length=393216 ir_seconds=30 max_streams=128 max_channels=1
pso=53 removed=0 refused=0 deviation=1
apu_missing=0 dsp_missing=0 break43ad94e=0
```

The `+0x43ad94e` breakpoint is gone. The APU and DSP control paths are both real.

## New first failure (stop and name, do not widen)

The title now reaches Bink (`bink2scarlett.dll`) and creates many new compute
PSOs; 191 fail with `hr=0x80070057` (`E_INVALIDARG`), then the title hits its
`+0xf2cc4b` breakpoint:

```text
D3D12-PSO compute failed hr=0x80070057 ... blake3=... bytes=...
D3D12-PSO compute failed hr=0x8007000e ... (a few out of memory)
BREAKPOINT rip=... game_scarlett_master.exe+0xf2cc4b
```

This is a shader/PSO slice, not the DSP. The created-PSO count stays 53; the new
compute modules are rejected by the host. `+0xf2cc4b` is the Bink/path-key assert
seen before, after those failures.

## Open records

- Colour twin for a UAV write to a depth target.
- Placed-resource contents unfilled until first use.
- `#344 pitch_texels` queued.
