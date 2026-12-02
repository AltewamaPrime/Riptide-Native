# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader + N1 `xmem`: bind-only is at 25 missing, all honest.** The loader maps the
prepared image and four title DLLs, redirects static TLS (index 2, 53,246 loads
patched), and binds **13 HLE / 477 host / 72 title / 25 missing**. Every title DLL is
at 0 missing. The first missing is `d3d12_xs.dll!D3D12ConfigureVirtualMemoryX`.

`xmem` is implemented over `riptide_mem`: 13 exports, each with a signature claim;
reservations, commits, physical allocation, mapping, refcounts and release go through
`AddressSpace`. `D3D12SerializeVersionedRootSignature` is a checked host alias to
`d3d12.dll`, counted as host, not HLE. Evidence:
`docs/evidence/2026-12-02/2026-12-02-missing-classification.md`.

The title's entry point still has **not** run. The live entry request in
`docs/REQUESTS.md` is unanswered. The lock freed, but the coordinator said not to queue
a second request until the first is answered; do not launch on your own.

## One next action

**Implement `GameInputCreate` (`GameInput.dll #1`) as the next self-contained HLE
module.** It is the only remaining missing surface that does not depend on the renderer
or the audio runtime. Reference: `victory-hle/src/modules/gameinput.rs` (the COM object
graph: object, device, reading, aggregate vtables). Port behaviour, not the translator's
copy path; one signature claim; bind ordinal 1 to it and keep the missing count moving
down honestly.

Do **not** stub the audio groups (`AcpHal`, `chad`, `xapu`), `d3d12_xs` device creation,
`xg_xs` or `XCRDAPI`. Each needs its runtime; a success return moves the next crash away
from the first cause.

## If the coordinator clears the launch

Run the exact lock-aware command in `docs/REQUESTS.md`, bounded to 120 s, release the
lock in `finally`, and write
`docs/evidence/2026-12-02/2026-12-02-loader-live-1.md` with the first failure line
first. If the first line is from `xmem`, it is an HLE result and names the export,
caller and arguments; fix the ABI, do not weaken the claim.

## Acceptance

- Live report exists, first failure line first: module, import, ordinal/name, address
  tried, provenance; entry fault includes RIP and module+RVA.
- `accept`, if called, names the caller's module+RVA.
- Missing count reflects real implementations only. No stubs added to reach zero.
- No game data enters the repository; cache/log paths are outside it.
- The 25-item classification in `2026-12-02-missing-classification.md` stays current
  when a surface moves.

## Last three results

| result | number | evidence |
|---|---|---|
| `xmem` over `riptide_mem` + serializer alias | 38 → 25 missing; 13 HLE / 477 host / 72 title; title DLLs all 0 missing | `docs/evidence/2026-12-02/2026-12-02-missing-classification.md` |
| Bind-only (before `xmem`) | 1 HLE / 476 host / 72 title / 38 missing; TLS index 2, 53,246 loads | `docs/evidence/2026-12-02/2026-12-02-loader-bind-only.md` |
| Windows loader path | map/bind/TLS/entry; tests + clippy clean | `crates/riptide-loader/src/{win,tls,thunks,resolve,boot}.rs`; `examples/run.rs` |

## Rules for this session

- **No blocking question dialogs.** For access, a long run, or a direction change,
  append to `docs/REQUESTS.md` and end the turn; the coordinator answers in the next
  prompt.
- **The lock is the arbiter, and the coordinator gates launches.** Take the lock with
  `CreateNew`, launch one bounded instance, release it in `finally`. Do not queue a
  second launch request while the first is unanswered.
- **The first failure is the result.** If the first line is `accept`, that is a title
  result (name the caller), not a loader bug.
- **N2 is core and has no copy fallback.** Temporal ring question parked until N4/N5 or
  a read/write trace.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).**
- No game data in the repo; the dump, exe and cache paths are runtime arguments.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
