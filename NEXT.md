# NEXT

Read this first. It answers "what do I do next" in under a minute. Rewritten at the
end of every work session.

**Updated:** 2026-12-02.

## Current milestone

**N1 - native continuing page allocator.** N0 (boot with our loader) is planned but
waits for a game session; N1 can run offline from the 2026-12-02 dump, so it starts
now. See `docs/PLAN.md`.

## One next action

Build `crates/riptide-dump`: parse `pages.txt`, resolve a 40-bit title address to
`(arena, offset)`, parse the 64-byte version-6 structure header, and prove the result
against the real dump.

## Acceptance

- `cargo test -p riptide-dump` passes with synthetic fixtures.
- A run against `C:\Users\Nix\Desktop\VIctory-research\dumps\2026-12-02` resolves all
  36,025 page-directory entries and reproduces the three known mappings in
  `docs/evidence/2026-12-02/2026-12-02-dump-map-check.md`.
- The header parser reads `0xcc7b80100` as version 6, marks `0x8002`, 192 elements,
  element offset `0x300`, and total size `(dword1 + 1) * 64`.
- The output is saved under `docs/evidence/2026-12-02/` with the command.

## Last three results

| result | number | evidence |
|---|---|---|
| Dump page directory and three mappings verified | 46,514 lines = 36,025 pages + 8,712 built + 1,772 packed + 4 walked + 1 frame; 3/3 mappings; 3/3 headers | `docs/evidence/2026-12-02/2026-12-02-dump-map-check.md` |
| RT gate for static BLAS | 1,395 rehydrated; 2,327,588 triangles; 0 mismatches / 15,000 rays | `public-v082/docs/rt-m0-gate.md:21-33`, `:196-236` |
| Translator's wall | 12.0 fps; 5,800-6,800 draws; 13.9 us/draw descriptors (8.2 us views); 55.8 ms/frame views | `public-v082/docs/riptide-hard-roads.md:10-25` |

## Rules for this session

- The title is not launched for N1. If a later task needs it, take the measurement
  lock first and say so in `NEXT.md`.
- No game data in the repo; the dump path is a runtime argument, never a fixture.
- Every claim gets a log path. Update `docs/STATUS.md` and `docs/journal.md` before
  ending the session.
