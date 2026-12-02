# Run 5 blocked by a leftover lock file

- Date: 2026-12-02
- Command: `powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 -Exe <title> -Cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-5`
- Result: **no title process launched.**

## What happened

The canonical launcher rebuilt the release runner and recorded its hash:

```text
runner sha256=1C735790555FE1755805A8CC1AD52DB193A0DE8DD1840F2309D2C9029D600BCC
LOCK HELD: C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock
```

`CreateNew` failed, so the script stopped before `Start-Process`. The lock was not
released by us because we never acquired it.

## Lock diagnosis

```text
FullName      : ...\public-v082\tools\game.lock
Length        : 32
CreationTime  : 12/2/2026 6:02:13 AM
LastWriteTime : 12/2/2026 6:02:13 AM
exclusive open: OPENED (not held)
content       : empty
processes     : no game/runner/RT probe process
```

The file is a leftover, not an active lock: an exclusive `Open` with `None` sharing
succeeds, which an owner holding the file would prevent. It is empty and no related
process is running. It is under the documented 45-minute stale threshold
(`focus-and-enter.ps1:35`), so the launcher did not remove it. Removing another tool's
lock file early is the one race the lock exists to prevent; the coordinator should clear
it or confirm it is stale.

## Hash launcher

`tools/run-bounded.ps1` is now the canonical launch path. It:

1. runs `cargo build --release` before anything else and aborts on failure;
2. computes the runner's SHA-256;
3. recomputes it before taking the lock and refuses on mismatch;
4. takes `game.lock` with `CreateNew`;
5. recomputes the hash immediately before `Start-Process` and refuses on mismatch;
6. passes `--runner-hash <sha256>` so `loader-report.txt` records the exact runner;
7. releases the lock in `finally`, even on failure.

The cache guard refuses any cache path inside the repository. The run 4 false start
cannot recur through this launcher: a binary that was not the one just built is
refused before launch, not noticed afterwards.

## Next

When the lock file is cleared (or confirmed stale), rerun the exact command above with
the same cache. The first line of that run is the first `MISSING-*` event, then parsed,
then bound, per the report format.
