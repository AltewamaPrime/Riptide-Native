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

## 2026-12-02 - N1.1: dump reader, and three corrections

**Correction: the structure root is a node index, not a pointer.** The first version
of `crates/riptide-dump/src/header.rs` said the root field was a console pointer and
deliberately did not bounds-check it. That was wrong. The gate scanner's
`Header::parse` (`foxhound-polish` branch `ws/rt-m0`,
`crates/victory-shader/examples/arena_scan.rs`) packs a node kind in the low 3 bits
(4 = box16, 5 = box32) and an index in the rest, and rejects `(root & 7)` outside
4..=5 or `(root >> 3) >= nodes`. My first independent scan, without that check, found
2,693 headers (0x8002: 1,406). Adding the check removed exactly 11 and reproduced the
gate: 2,682 total, 4/251/1,395/762/270 by marks. Evidence:
`docs/evidence/2026-12-02/2026-12-02-page-directory-verify.md`. Why it matters: a
scanner without the root check counts 11 false structures, so the gate count was
right and my first count was not.

**N1.1 is done.** `crates/riptide-dump` parses `pages.txt`, resolves a 40-bit address
across page boundaries, reads arena bytes, parses the 64-byte header, and scans all
37 arenas. It is pure: no device, no title. Tests: 15 unit, 1 opt-in real-dump
integration, 1 doc test; `clippy -D warnings` clean. The real-dump run round-trips
36,025/36,025 page entries, matches the three known mappings and headers, and
reproduces the gate scan. Commit `aaacf87`; evidence as above.

**Three mapping passes changed the architecture.**
- The loader is not a guest loader: it maps the Xbox PE as a DLL and runs the title
  natively, so guest VA is process VA. There is no address translation to port
  (`docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md:65-70`).
- The translator has no guest allocator and no ring heap: `memory.rs` is a page
  mirror/cache, and its arena free-list is a host free-list
  (`.../2026-12-02-translator-loader-memory.md:148-160`). N1 and N2 are new code.
- The replay capture is post-translation host D3D12, not the title's console stream;
  the title's inline packet writer is disabled, and no PM4 decoder exists. Detiling is
  never exercised by replay because `contents.bin` is host-layout
  (`.../2026-12-02-translator-replay-detiling.md:14-38`, `:97-121`, `:220-222`).
- The shader pipeline library is adapter/driver-bound, about 1.3 GB, and some
  pipelines bypass it; coverage is VS/PS/CS/MS only
  (`.../2026-12-02-translator-shader-compile.md`).

Consequences, applied to ADR 0001 and PLAN N1-N4: N1 owns the `XMem*` ABI and the
shader-visible page table; N2 starts by defining the ring contract; N3 ships its own
pack, not the translator library; N4's frame source is our runtime's IR, and its
detiling acceptance needs an explicit test.
