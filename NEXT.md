# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N1 - native continuing page allocator.** The offline reader (N1.1) is done. N0
(boot with our loader) is planned but waits for a game session; N1 continues offline.
See `docs/PLAN.md`.

## One next action

Write **ADR 0002: `riptide-mem` ownership, the 40-bit page table, and the `XMem*` ABI
subset**, then scaffold the device-free page table it describes.

Start from `docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md` (the
`xmem.rs` model and the `memory.rs` page directory) and the verified dump map. The ADR
must name, with `file:line`: the address ranges, the 64 KiB page / 4 KiB page-number
rule, placeholder reserve + lazy commit, continued runs, aliases, and which `XMem*`
entry points the title actually imports.

## Acceptance

- ADR 0002 is accepted and names every owned fact and every non-goal.
- `crates/riptide-mem` builds with no D3D12/Windows-device dependency.
- A page table test maps, continues, aliases, decommits and recommits a 40-bit range;
  no two live pages alias unless mapped; continued pages preserve every byte;
  recommitted pages read zero.
- The table can represent all 36,025 page-directory entries from the 2026-12-02 dump
  (the reader that proves the mapping is `riptide-dump`).

## Last three results

| result | number | evidence |
|---|---|---|
| N1.1 dump reader and independent gate scan | 36,025/36,025 pages; 2,682 headers, marks 4/251/1,395/762/270; 15+1+1 tests; clippy clean | `docs/evidence/2026-12-02/2026-12-02-page-directory-verify.md`; commit `aaacf87` |
| Translator machinery map | loader: guest VA = process VA, no allocator/ring heap; replay: post-translation host D3D12, no PM4; shader: VS/PS/CS/MS only, library ~1.3 GB adapter-bound | three files under `docs/evidence/2026-12-02/`; ADR 0001 |
| Translator's wall | 12.0 fps; 5,800-6,800 draws; 13.9 us/draw descriptors (8.2 us views); 55.8 ms/frame views | `public-v082/docs/riptide-hard-roads.md:10-25` |

## Rules for this session

- The title is not launched for N1. If a later task needs it, take the measurement
  lock first and say so here.
- No game data in the repo; the dump path is a runtime argument, never a fixture.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
