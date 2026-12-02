# Status

The scoreboard. Every line has evidence: a commit hash, a log path with its command,
or a primary source. If it has none, it is not done.

Last updated: 2026-12-02 (project start).

## Done

| item | evidence |
|---|---|
| Repository, licence, contribution and evidence rules | this commit; `README.md`, `CONTRIBUTING.md`, `LICENSE` |
| Reference documents read and summarised | `docs/journal.md` entry 2026-12-02; `docs/evidence/2026-12-02/` |
| Reuse/rewrite decision | `docs/decisions/0001-reuse-or-rewrite.md` |

## In progress

| item | state | evidence |
|---|---|---|
| N0 repository and evidence discipline | scaffolding written, first commit pending | this tree |
| Translator machinery map | 3 mapping passes dispatched | `docs/evidence/2026-12-02/` |

## Blocked

| item | blocked on | evidence |
|---|---|---|
| N4 zero-error replay | needs a native command-stream decoder; not started | - |

## Not started

N1 page allocator, N2 ring heap, N3 AOT pack, N5 live swapchain, N6 polish.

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
| page directory entries | 36,025 | `rt-m0-gate.md:39-48` |
