# Journal

Append-only. New entries at the bottom. Never rewrite an entry; append a correction
with the date and the reason.

---

## 2026-12-02 - Project start

Repository created. Read, in order: `public-v082/docs/rt-m0-gate.md`,
`fork-ray-tracing.md`, `riptide-rt-programme.md`, `riptide-hard-roads.md`, plus
`foxhound-polish/docs/replay.md`. Started mapping the translator's reusable machinery
(loader, memory, detiling, capture/replay, shader compile) with subagents; findings go
to `docs/evidence/2026-12-02/`.

Starting position, all from the documents above unless marked otherwise:

- Translator: 12.0 fps median, 1440p internal, RT on, ~5,800-6,800 draws, 83-110 ms
  frame, ~84% card busy, ~80-100 ms CPU of which ~81% descriptor tables
  (`riptide-hard-roads.md:10-25`).
- Descriptor work is 13.9 us/draw, 8.2 us view resolution; 6,800 draws implies
  55.8 ms/frame of view resolution alone (arithmetic in the same table).
- The cheap translator switches are exhausted: cross-list caching 0-1 reuse/frame,
  placed-word cache 0.7 us of 13.9, descriptor cache 100% for 2% of the frame,
  indirect merging could join 0 of ~11,600 executions (maintainer brief; not yet
  re-measured here - UNVERIFIED in this repo until a log is attached).
- RT gate is open for 1,395 rehydrated static BLAS: 2,327,588 triangles, 0
  mismatches on 15,000 rays (`rt-m0-gate.md:21-33`, `:196-236`). 270 structures
  remain packed and are not recoverable from the arenas alone (`:238-245`).
- The dump is 37 arenas x 64 MiB = 2.31 GiB, `pages.txt` has 36,025 page-directory
  lines and 8,712 `built` lines (`rt-m0-gate.md:39-52`).

Decisions made this session are in `docs/decisions/`. Nothing has been run against the
title; the game was not launched.
