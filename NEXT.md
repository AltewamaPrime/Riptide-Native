# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader.** `crates/riptide-pe` parses the title and `crates/riptide-loader`'s
`prepare()` patches it: DLL true, entry 0, imports 0, TLS callbacks 0, 3 tests. The
parse report is `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md`; prepare is
`2026-12-02-loader-prepare.md`. Map, bind, TLS callbacks and entry are next. Do not
launch until the maintainer confirms nothing else is measuring.

## One next action

Add **map, bind, TLS callbacks and entry** to `crates/riptide-loader`:

- map the prepared image and the four title DLLs as real PE modules, dependency-first;
- bind all 68 modules / 587 imports with provenance (`ours`/`host`/`title`/`stub`),
  using `plan_image` and the Windows resolver; write the IAT slots only after the plan
  is complete;
- resolve the 24 ordinals from the **loaded module's export table at run time**
  (ADR 0006), never a hardcoded table;
- record a `SignatureClaim` for every HLE route (name, arity, convention, checked_by);
  no claim means no HLE route, host or failure;
- install the `accept` loud-failure stub with the caller's module+RVA in its log;
- run the two TLS callbacks, then start the entry point at
  `base + PreparedImage.info.entry_rva` on a thread with the image's stack size.

The first live report follows `docs/BOOT_REPORT.md`: failure first, then parsed, then
bound.

## Acceptance

- `prepare()` tests pass; map/bind tests pass on a synthetic image.
- The title's 68 import modules bind with a provenance; the 23 `WS2_32` ordinals and
  `GameInput.dll #1` resolve to names/addresses from the loaded modules; any missing
  export is a listed failure, not a guess.
- Every HLE bind record carries a signature claim (arity, convention, checked_by); a
  name without a claim does not route to HLE.
- The four title DLLs are mapped as modules from the user's folder, not shimmed.
- TLS callbacks run once, then entry starts at `base + info.entry_rva`.
- The live report follows `docs/BOOT_REPORT.md`: first failure first (module, import,
  ordinal/name, address tried, provenance), then parsed, then bound. An entry fault
  names RIP, module, RVA and the last five imports bound.
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
  are clean.

## Last three results

| result | number | evidence |
|---|---|---|
| Binding plan | `Resolver`/`Resolution`/`BindReport`; first failure in image order; 2 tests | `crates/riptide-loader/src/plan.rs` |
| N0.2 `prepare()` | DLL true, entry 0, imports 0, TLS callback 0; 3 tests; BLAKE3 `b99f876b…` | `docs/evidence/2026-12-02/2026-12-02-loader-prepare.md` |
| Loader report 0 | 10 sections; 68 modules / 587 symbols; 1 export; 2 TLS callbacks; 24 ordinals; 8 ours / 56 host / 4 title / 0 stub | `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md` |

## Rules for this session

- **Do not launch the title without confirmation.** When the maintainer confirms the
  machine is free, take `tools/game.lock` from the riptide tools folder before
  launching, and release it after. Do not launch for N2 at all.
- **N2 is core and has no copy fallback.** Placement is part of "native"; a copy path
  is debug-only, off by default, and cannot make a milestone pass (ADR 0004). The
  placement contract is known; the temporal ring question is parked until N4/N5 or a
  read/write trace.
- **HLE reuse is deliberate.** ADR 0005: port the seven console modules with
  attribution; keep the behavior and tests; redo the translator's copy/renderer path.
- **A name is not a contract.** HLE routing requires a `SignatureClaim`
  (`bind.rs`); no claim means host or failure, never a guessed route.
- **`accept` is a loud failure, not host passthrough.** The stub returns
  `WSAENETUNREACH` and reports the call; if the title calls it before the world, the
  first live report names it. The rest of the socket family follows the host-socket
  invariant in ADR 0006: `socket` returns the host handle, and we do not mix a second
  handle table with it.
- **Stay on D3D12; low memory from N1; dual-mode only if measured (ADR 0007).** No
  Vulkan switch on a self-reported table. The 8 GB profile is a design input, and a
  real 8 GB/non-ReBAR card is required before claiming 8 GB performance. The named
  evidence ask is a contributor session on real 8 GB hardware, same route/build,
  `LowMemory` profile, tracked with a `hardware/8gb` label.
- **N4 must not depend on translator replay.** Issue #25 replay work is
  translator-only; our frame source is our runtime's IR.
- No game data in the repo; the dump and exe paths are runtime arguments, never
  fixtures.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
