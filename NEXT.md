# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N1 - native continuing page allocator.** ADR 0002 is accepted; the offline reader
(N1.1) is done. N0 waits for the GPU benchmark to finish; N2 is blocked on a second
capture (ADR 0003). N1 is the right offline place to be.

## One next action

Scaffold **`crates/riptide-mem`** from ADR 0002: the sparse page table, the
physical-page pool, and the ten operations (`reserve`, `commit`, `decommit`,
`release`, `allocate_physical`, `free_physical`, `map`, `unmap`, `alias`, `query`),
with synthetic tests and no device dependency.

Use ADR 0002's invariants as the test list. Do not port
`victory-gpu/src/memory.rs`; it is a mirror/cache. The Windows section/placeholder
provider comes later, behind the arena trait, when `riptide-runtime` needs it.

## Acceptance

- `cargo test -p riptide-mem` passes with no Windows/D3D12 feature enabled.
- The table maps, commits, decommits, releases, continues, aliases and queries a
  synthetic 40-bit range.
- No two live pages alias unless mapped; a continued allocation preserves every byte;
  decommit then recommit reads zero; freeing a mapped physical page fails loudly.
- Physical page numbers are 4 KiB-frame numbers, multiples of 16; the title's 21-bit
  `number >> 4` is representable.
- The table can represent all 36,025 page-directory entries from the 2026-12-02 dump
  (the reader that proves the mapping is `riptide-dump`).

## Last three results

| result | number | evidence |
|---|---|---|
| N1.1 dump reader and independent gate scan | 36,025/36,025 pages; 2,682 headers, marks 4/251/1,395/762/270; 15+1+1 tests; clippy clean | `docs/evidence/2026-12-02/2026-12-02-page-directory-verify.md`; commit `aaacf87` |
| Import census and ADR 0002 | 68 DLLs, 587 symbols, all 12 `XMem*`; hooks at RVA `0x6844380`; 14-row ABI/invention split | `docs/evidence/2026-12-02/2026-12-02-exe-import-census.md`; `docs/decisions/0002-memory-page-table-and-xmem-abi.md` |
| N2 evidence gate | constants ring at `0x34e10000`; 185 MB pool at `0x34310000`; no submission-ring spec; N2 blocked | `docs/decisions/0003-ring-heap-evidence-gate.md` |

## Rules for this session

- **Do not launch the title.** A GPU traversal microbenchmark is running; the
  maintainer will say when it is done. Then take `tools/game.lock` from the riptide
  tools folder before launching, and never during another measurement.
- **N2 is blocked.** Do not invent a ring address layout from the 185 MB figure; ADR
  0003 says what second capture is needed.
- **N4 must not depend on translator replay.** Issue #25 replay work is
  translator-only; our frame source is our runtime's IR.
- No game data in the repo; the dump path is a runtime argument, never a fixture.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
