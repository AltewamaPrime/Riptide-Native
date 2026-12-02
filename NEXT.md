# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N1 page table is green; N0 loader is next.** `crates/riptide-mem` implements the
device-free model from ADR 0002 and its tests pass (commit `8705af9`). N2's contract is
now known from the XMem trace (2,259.1 MiB virtual over 6,345 physical pages, one frame);
its implementation waits on N0/N1. The GPU benchmark is still running, so do not
launch the title.

## One next action

Start the loader port with **`crates/riptide-pe`**: port the PE32+ reader from the
reference `victory-pe` (DOS/PE headers, sections, imports, TLS, entry, image base,
stack sizes), with synthetic fixtures and an opt-in test against the user-supplied exe.

This is the foundation N0 needs. The `riptide-loader` crate (`prepare()`, map, bind,
TLS redirect, entry) follows; the XMem export layer over `riptide-mem` comes after
that, before the first boot attempt.

## Acceptance

- `cargo test -p riptide-pe` passes with a synthetic PE fixture.
- `ImageInfo::parse` accepts PE32+/AMD64 only, captures sections, imports, TLS,
  `image_base`, `size_of_image`, `entry_rva`, stack reserve/commit and the exception
  table, and rejects malformed bounds with a typed error.
- An opt-in test parses the user-supplied exe when `RIPTIDE_TITLE_EXE` is set; it does
  not launch it and copies no bytes into the repo.
- `cargo clippy --workspace --all-targets -- -D warnings` is clean.

## Last three results

| result | number | evidence |
|---|---|---|
| N1.2 device-free page table | 3 unit + 17 integration + 1 doc test; clippy clean; ten operations; 36,025-page reservation representable | `docs/evidence/2026-12-02/2026-12-02-riptide-mem-tests.md`; commit `8705af9` |
| Import census and ADR 0002 | 68 DLLs, 587 symbols, all 12 `XMem*`; hooks at RVA `0x6844380`; 14-row ABI/invention split | `docs/evidence/2026-12-02/2026-12-02-exe-import-census.md`; `docs/decisions/0002-memory-page-table-and-xmem-abi.md` |
| N2 trace analysed | 37,142 calls; 36,146 ring pages at `0xe1fe00000..0xead110000` (2,259.1 MiB) over 6,345 physical pages (396.6 MiB), 29,801 aliases, all maps at frame 89; 185 MB reservation is a separate boot heap | `docs/evidence/2026-12-02/2026-12-02-xmem-trace-analysis.md`; `docs/decisions/0003-ring-heap-evidence-gate.md` |

## Rules for this session

- **Do not launch the title.** The GPU traversal benchmark is in flight; the
  maintainer will say when it is done. Then take `tools/game.lock` from the riptide
  tools folder before launching, and never during another measurement.
- **N2 is core and has no copy fallback.** Placement is part of "native"; a copy path
  is debug-only, off by default, and cannot make a milestone pass (ADR 0004). The
  contract is known from the trace; the implementation waits on N0/N1. Snapshots are
  optional and only for temporal content.
- **N4 must not depend on translator replay.** Issue #25 replay work is
  translator-only; our frame source is our runtime's IR.
- No game data in the repo; the dump and exe paths are runtime arguments, never
  fixtures.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
