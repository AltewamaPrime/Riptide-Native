# Live loader run 16 attempt 1: blocked by the game lock; no title launched

- Date: 2026-12-02
- Mode requested: entry, real device (`RIPTIDE_D3D12_REAL=1`, launcher `-RealDevice`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-16`
- Runner: `sha256=719D2454179BB98C85F99B567FFECACF9F4B721E010F8E8801C2A0B72BB30062`
- Result: **not launched**

## What happened

`tools/run-bounded.ps1` rebuilt the release runner (hash above) and stopped at the
lock before `Start-Process`:

```text
runner sha256=719D2454179BB98C85F99B567FFECACF9F4B721E010F8E8801C2A0B72BB30062
LOCK HELD: C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock
```

The lock is fresh and owned:

```text
content:  22804 lift-capture 2026-12-02T07
created:  2026-12-02 07:48:40
PID 22804: powershell, started 07:48:40, CPU 0.33 s, alive
age:      0.3 min at the attempt
```

It is another tool's active run, not a stale file: the creating process is alive, so it
was not removed. Per the one-instance rule, the title was not launched and no lock was
taken or cleared.

## What was ready

The command-list slice is implemented and tested:

- `CreateCommandListX` (device slot 73) maps the console description
  `{kind, flags, nodes, barrier_batch}` to a real host graphics command list, with host
  node mask 0 and the console kind as the host type.
- The list wrapper carries the console prefix (put/limits at `+0x18..+0x40` all zero, so
  the title's inline records fall back to the table), the console description at
  `+0x960`, and the real host list.
- `Close` (slot 9) and `Reset` (slots 10 and 139) forward to the host. `Reset` checks the
  list kind against the allocator's console and host kinds first and fails with both
  kinds and the caller RVA on a mismatch.
- Known recording slots (draw, dispatch, copy, pipeline, barrier, heaps, root signature)
  are named failures for this slice; the counters for calls, draws, dispatches and copies
  are in place, and the first list's first twenty calls are traced with callers.
- `flags=0x2` is decoded, not passed: it is not `D3D12CONS_COMMAND_LIST_FLAG_NONE` (0) or
  the recovered `ENABLE_IB_CHAINING` (1); it is recorded as an unrecovered console-only
  recording hint. `barrier_batch=0` means no explicit batching; the host has no flags or
  batching argument.

## Cleanup

No title process started, so no mounts were created and no dump was written. The runner
was rebuilt only.

## Next

Rerun the canonical launcher with the same cache when the lock clears:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe 'C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe' `
  -Cache 'C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-16' `
  -RealDevice
```

Do not remove or override the lock; it belongs to PID 22804's active `lift-capture`.
