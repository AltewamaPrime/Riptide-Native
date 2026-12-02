# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: seven live runs. The assert at `+0x2237178` is a title lookup miss, not an
HLE object.** Run 7's VEH found `rsi=0xd01539b00` in **private/heap**, `[rsi]=0`,
`+0xc=0`; the creation site is title code at `0x2236d85` (a zeroed 0x28-byte
allocation). It is passed to `0x2236e00`, whose lookup at `0x56eb10` fails, leaving the
output field zero and reaching `int3`. No GameInput/DStorage/QAPI object is involved.

Bind-only: **23 HLE / 470 host / 72 title / 22 missing**, 22 traps, title DLLs 0.
Evidence: `docs/evidence/2026-12-02/2026-12-02-loader-live-7.md`.

## One next action

**Run 9 is requested in `docs/REQUESTS.md`; do not launch it on your own.** Run 8 mounted
G:/T: and the assert stayed at `+0x2237178`; it also called `DStorage OpenFile` for the
first time and a sixth QAPI pair appeared. The VEH now scans the stack, registers and
key buffers for the full path; run 9 answers whether the path changed and what
`OpenFile` was asked to open.

If refused: take the mount producer apart (`0x643d60` initialises the cache; find who
registers roots) and the `OpenFile` caller at `+0x28c8c21` offline. Do not create
`D:\LocalDumps` and do not write `+0xc`.

Storage is now its own milestone (ADR 0010): a real `OpenFile`/queue/BCPack path, not a
fake. It is not started until the path/OpenFile questions are answered.

## Acceptance

- The lookup key/table is named from code, not guessed.
- Any change fixes the producer, never the symptom field.
- The live report is first failure, then parsed, then bound, with caller module+RVA.
- Missing count falls only for real implementations with claims (22 now).
- No game data enters the repository; cache/log paths are outside it.

## Last three results

| result | number | evidence |
|---|---|---|
| Live run 8 + mounts | G:/T: mounted; assert same `+0x2237178`; `OpenFile` and sixth QAPI pair; path not yet recovered | `docs/evidence/2026-12-02/2026-12-02-loader-live-8.md` |
| Fixed G:/T: mounts | `DefineDosDeviceW` maps title folder → G:, `<cache>/temp` → T:, probes both; 2 tests | `src/mounts.rs`; ADR 0011 |
| Run 7 + QAPI rejection | `rsi` private/heap; lookup is a path resolver for `D:\LocalDumps`; QAPI registry hypothesis rejected | `docs/evidence/2026-12-02/2026-12-02-loader-live-7.md`; ADR 0010 |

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
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
