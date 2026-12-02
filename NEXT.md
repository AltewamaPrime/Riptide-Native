# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 is done: the title creates its own real device and queues.** Run 13
(`docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`) used the real path
(`RIPTIDE_D3D12_REAL=1`) and created a host `ID3D12Device` (12_0), answered
`GetCustomHeapProperties` for heap kinds 1/2/3, and created a real direct
`ID3D12CommandQueue`. Everything after the device/queues is the renderer.

Run 14 (`docs/evidence/2026-12-02/2026-12-02-loader-live-14.md`) added the fence and
console-queue slice: five shared host fences (`flags=0x1`) and four real host COMPUTE
queues from `CreateCommandQueueX` (console engines 1, 2, 3 and engine 0/queue 1). The
queue mapping is logged once per distinct console key.

Run 15 (`docs/evidence/2026-12-02/2026-12-02-loader-live-15.md`) added the real DIRECT
host allocator; the title then named `CreateCommandListX` (slot 73) with the same
allocator and the console description `{kind=0 DIRECT, flags=2, nodes=1,
barrier_batch=0}`.

The command-list slice is implemented: a real host graphics list from slot 73, Close at
9, Reset at 10 and 139, allocator/list kind pairing with both kinds and the caller RVA,
and stream counters (calls/lists/draws/dispatches/copies, first twenty calls of the
first list). The flags are decoded, not passed: `flags=2` is an unrecovered console-only
recording hint, not the known `ENABLE_IB_CHAINING=1`.

Bind-only: **31 HLE / 463 host / 72 title / 21 missing**, 21 traps. Tests: 61.

## One next action

**Rerun run 16 when the game lock clears.** The first attempt was blocked before launch
by an active `lift-capture` lock (PID 22804); it was not removed. The exact command:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe 'C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe' `
  -Cache 'C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-16' `
  -RealDevice
```

Run 16 names the first recording method the title calls after `CreateCommandListX` and
`Reset` (draw, dispatch, copy, pipeline, barrier, heaps, root signature), and the
`D3D12-LIST`/`D3D12-STREAM` lines give the first stream counts. The first texture,
buffer or swapchain still gets the N3 resource policy written before it is wrapped.

## Acceptance

- The first live failure is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (21 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Run 16 attempt 1 | `LOCK HELD` (PID 22804, lift-capture); runner built; no title launched | `docs/evidence/2026-12-02/2026-12-02-loader-run16-blocked.md` |
| Command list + counters | real host graphics list from slot 73; Close/Reset 9/10/139; allocator/list kind check; flags decoded; stream counters | `crates/riptide-loader/src/hle/d3d12_xs.rs`; `docs/plans/N3-entry.md` |
| Live run 15 + allocator | real DIRECT host allocator; next `CreateCommandListX` (slot 73, DIRECT desc); assert `+0x2478b7b` | `docs/evidence/2026-12-02/2026-12-02-loader-live-15.md` |

## Rules for this session

- **No blocking question dialogs.** Access, a long run or a direction change goes into
  `docs/REQUESTS.md`; end the turn and the coordinator answers.
- **One bounded instance per approval.** Launch only through
  `tools/run-bounded.ps1` (rebuild, hash, lock, recheck, launch). If the lock is free
  and the run is approved, launch promptly; if an active run holds it, wait or stop.
- **A breakpoint VEH logs and passes the exception on.** Never swallow it or continue
  past an assert.
- **Never fabricate a field to pass a check.** `[rsi+0xc]` is a symptom; find its
  producer.
- **A static import census is a lower bound (ADR 0008).**
- **Input and storage objects are instruments (ADRs 0009, 0010).**
- **The device is real behind `RIPTIDE_D3D12_REAL=1`; the instrument stays for
  comparison (ADR 0013).**
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
