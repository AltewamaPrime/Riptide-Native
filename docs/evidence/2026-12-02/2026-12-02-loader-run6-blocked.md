# Run 6 attempt 1 blocked by an active RT run

- Date: 2026-12-02
- Command: `powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 -Exe <title> -Cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-6`
- Result: **no title process launched.**

## What happened

The canonical launcher rebuilt the release runner and recorded its hash:

```text
runner sha256=5A877AABF9C258AA910C1DECAB5FBEDE0BDEB810EA4957171C646507B306D210
LOCK HELD: C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock
```

`CreateNew` failed, so the script stopped before `Start-Process`; no lock was acquired
and nothing was launched.

## Lock holder

Unlike run 5's leftover, this is an active run:

```text
lock content : 23016 m2c-fallback 2026-12-02T06...
lock created : 12/2/2026 6:17:53 AM
process      : victory-rtcache.exe (PID 1556), started 6:18:01 AM, 305 s CPU
command line : victory-rtcache.exe run <title> --console series-x --execute
```

The lock is fresh and the process is executing the title. It is not stale and was not
removed. The launch waits for the coordinator to clear it or for the run to finish.

## Done while blocked

ADR 0010 now records the storage scoping rule for run 6:

- if `OpenFile` or `CreateQueue` is named, storage stops being a boot instrument and
  becomes its own DirectStreaming/BCPack milestone;
- if the assert moves without a storage method, the factory object alone was enough and
  storage stays deferred.

Commit: `3b6e0d3`.

## Next

When the lock is free, rerun the exact canonical command with cache `riptide-live-6`.
The first line of that run is the first failure, then parsed, then bound.
