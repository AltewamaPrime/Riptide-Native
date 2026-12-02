# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader: bind-only passes; live entry awaiting the lock.** The loader maps the
prepared image and four title DLLs, redirects static TLS (index 2, 53,246 loads
patched), and binds the imports: **1 HLE / 476 host / 72 title / 38 missing**. The
first missing is `xmem.dll!XMemAlloc`. The title's entry point has not run.

The live entry run is requested in `docs/REQUESTS.md`; the lock is held by an RT probe
at request time. Do not launch in this turn.

## One next action

If `public-v082\tools\game.lock` is free and the coordinator answers the request: run
the exact command in `docs/REQUESTS.md`, bounded to 120 s, release the lock in
`finally`, and write `docs/evidence/2026-12-02/2026-12-02-loader-live-1.md` with the
first failure line first.

If the lock is still held: continue offline. The first called missing surface is
almost certainly `xmem`; implement it against `riptide-mem` (ADR 0002) and re-request.
Do not launch, and do not use a blocking question.

## Acceptance

- Live report exists, with the first failure line first: module, import,
  ordinal/name, address tried, provenance; entry fault includes RIP, module, RVA and
  the last five imports bound.
- `accept`, if called, names the caller's module+RVA.
- No game data enters the repository; cache/log paths are outside it.
- Bind-only baseline remains `docs/evidence/2026-12-02/2026-12-02-loader-bind-only.md`.

## Last three results

| result | number | evidence |
|---|---|---|
| Bind-only run | 1 HLE / 476 host / 72 title / 38 missing; first missing `xmem.dll!XMemAlloc`; TLS index 2, 53,246 loads | `docs/evidence/2026-12-02/2026-12-02-loader-bind-only.md` |
| Windows loader path | map/bind/TLS/entry; 11 loader tests; clippy clean | `crates/riptide-loader/src/{win,tls,thunks,resolve,boot}.rs`; `examples/run.rs` |
| N0.2 `prepare()` | DLL true, entry 0, imports 0, TLS callback 0; 3 tests; BLAKE3 `b99f876b…` | `docs/evidence/2026-12-02/2026-12-02-loader-prepare.md` |

## Rules for this session

- **No blocking question dialogs.** For access, a long run, or a direction change,
  append to `docs/REQUESTS.md` and end the turn; the coordinator answers in the next
  prompt.
- **The lock is the arbiter.** Take `public-v082\tools\game.lock` with `CreateNew`,
  launch one bounded instance, release it in `finally`, even on failure. If it is
  held, do not launch.
- **The first failure is the result.** If the first line is `accept`, that is a title
  result (name the caller), not a loader bug.
- **N2 is core and has no copy fallback.** Placement contract known; temporal ring
  question parked until N4/N5 or a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
