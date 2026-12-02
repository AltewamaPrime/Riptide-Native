# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N0 loader.** `crates/riptide-pe` parses the title: 10 sections, 68 import modules /
587 symbols, 1 export `__XMemAllocationHooks__`, 2 TLS callbacks, no delay imports.
The first report is `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md`; binding
is not attempted yet. N2's placement contract is known from the trace; its temporal
question is parked. The GPU benchmark is done, but do not launch until the maintainer
confirms nothing else is measuring.

## One next action

Build **`crates/riptide-loader`**: port `prepare()` (DLL-ify a copy, zero the entry
point and checksum, clear the import directory and bound imports, clear TLS callbacks),
then map, bind imports, run TLS callbacks, and start the entry point. Use synthetic
fixtures first; the live title run waits for a confirmed session and
`tools/game.lock`.

The first loader report has exactly three sections: **what parsed, what bound, what
failed.** The failure list comes first in the message.

## Acceptance

- `prepare()` produces a patched copy with `IMAGE_FILE_DLL` set, the entry point and
  checksum zeroed, `FORCE_INTEGRITY` cleared, the import directory pointing at its null
  terminator, and the TLS callback pointer cleared; tests on a synthetic PE.
- The loader maps the image and sibling DLLs, binds every import through a resolver
  that records provenance (ours/host/title/stub), and reports counts per class.
- TLS callbacks run once, then the entry point starts on a thread with the image's
  stack size.
- The first live report lists **parsed / bound / failed**, with every unresolved
  import, ordinal, missing DLL and fault named. No "should work".
- `cargo test --workspace` and `cargo clippy --workspace --all-targets -- -D warnings`
  are clean.

## Last three results

| result | number | evidence |
|---|---|---|
| N0.1 PE parse | 10 sections; 68 modules / 587 symbols; 1 export; 2 TLS callbacks; 0 delay imports | `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md` |
| XMem trace analysed | 37,142 calls; 36,146 ring pages at `0xe1fe00000..0xead110000` (2,259.1 MiB) over 6,345 physical pages (396.6 MiB), 29,801 aliases, all maps at frame 89; 185 MB reservation is a separate boot heap | `docs/evidence/2026-12-02/2026-12-02-xmem-trace-analysis.md`; ADR 0003 |
| N1.2 device-free page table | 3 unit + 17 integration + 1 doc test; clippy clean; ten operations | `docs/evidence/2026-12-02/2026-12-02-riptide-mem-tests.md`; commit `8705af9` |

## Rules for this session

- **Do not launch the title without confirmation.** The GPU is free, but another
  measurement may start. When confirmed, take `tools/game.lock` from the riptide
  tools folder before launching, and release it after. Do not launch for N2 at all.
- **N2 is core and has no copy fallback.** Placement is part of "native"; a copy path
  is debug-only, off by default, and cannot make a milestone pass (ADR 0004). The
  placement contract is known; the temporal ring question is parked until N4/N5 or a
  read/write trace.
- **N4 must not depend on translator replay.** Issue #25 replay work is
  translator-only; our frame source is our runtime's IR.
- No game data in the repo; the dump and exe paths are runtime arguments, never
  fixtures.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
