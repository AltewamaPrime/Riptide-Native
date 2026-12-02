# Status

The scoreboard. Every line has evidence: a commit hash, a log path with its command,
or a primary source. If it has none, it is not done.

Last updated: 2026-12-02.

## Done

| item | evidence |
|---|---|
| Repository, licence, contribution and evidence rules | `e124014`; `README.md`, `CONTRIBUTING.md`, `LICENSE` |
| Reference documents read and summarised | `e124014`; `docs/journal.md` entry 2026-12-02 |
| Reuse/rewrite decision (ADR 0001) | `e124014`; `docs/decisions/0001-reuse-or-rewrite.md`; N4 non-dependency constraint added 2026-12-02 |
| Translator machinery map: loader/memory | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md` |
| Translator machinery map: replay/detiling | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md` |
| Translator machinery map: shader/AOT | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-translator-shader-compile.md` |
| N1.1: page-directory and header reader (`riptide-dump`) | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-page-directory-verify.md` |
| Dump map and gate scan independently reproduced | `aaacf87`; 36,025/36,025 pages; 2,682 headers; marks 4/251/1,395/762/270 |
| Import/export census of the user-supplied exe | `docs/evidence/2026-12-02/2026-12-02-exe-import-census.md`; `tools/pe_census.py` |
| ADR 0002: page table and XMem ABI split | `docs/decisions/0002-memory-page-table-and-xmem-abi.md` |
| ADR 0003: ring heap evidence gate | `docs/decisions/0003-ring-heap-evidence-gate.md` |

## In progress

| item | state | evidence |
|---|---|---|
| N1: `riptide-mem` page table and XMem state machine | ADR 0002 accepted; code not started | `NEXT.md`; `docs/PLAN.md` N1 |
| N0: boot with our loader | loader map and import census done; no code ported; waits for the GPU benchmark to finish | `docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md:13-63`; `docs/journal.md` entry 2026-12-02 |

## Blocked

| item | blocked on | evidence |
|---|---|---|
| N2: ring heap placement | a second capture showing the rotation; no implementation exists in the reference tree | `docs/decisions/0003-ring-heap-evidence-gate.md` |
| N4: zero-error replay | our runtime's command IR; translator captures are post-translation host D3D12 and must not be a dependency | `docs/decisions/0001-reuse-or-rewrite.md` (hard constraint); `docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md:14-38` |

## Not started

N3 AOT pack, N5 live swapchain, N6 polish.

## Numbers we are allowed to quote

| number | value | source |
|---|---|---|
| translator median, 1440p internal, RT on | 12.0 fps | maintainer brief; `riptide-hard-roads.md:10-25` |
| draws per frame | 5,800-6,800 | same |
| descriptor work per draw | 13.9 us (8.2 us views) | `riptide-hard-roads.md:15-16` |
| static BLAS rehydrated | 1,395 | `rt-m0-gate.md:91-96` |
| extracted triangles | 2,327,588 | `rt-m0-gate.md:162-165` |
| RT validation | 0 mismatches / 15,000 rays | `rt-m0-gate.md:210-219` |
| dump size | 37 x 64 MiB = 2.31 GiB | `rt-m0-gate.md:39-48` |
| page-directory entries | 36,025 | `rt-m0-gate.md:39-48`; verified `2026-12-02-page-directory-verify.md` |
| version-6 headers | 2,682 (4 / 251 / 1,395 / 762 / 270) | `rt-m0-gate.md:86-96`; verified `2026-12-02-page-directory-verify.md` |
| page entries round-tripped | 36,025 / 36,025 | `2026-12-02-page-directory-verify.md` |
| `riptide-dump` tests | 15 unit + 1 integration + 1 doc | `2026-12-02-page-directory-verify.md` |
| title imports | 68 DLLs, 587 symbols, all 12 `XMem*` | `2026-12-02-exe-import-census.md` |
| `__XMemAllocationHooks__` | RVA `0x6844380` | `2026-12-02-exe-import-census.md` |
