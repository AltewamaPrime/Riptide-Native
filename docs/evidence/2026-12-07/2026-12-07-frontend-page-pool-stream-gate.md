command: native session, debugger attach after frame 100 (run A) and frame 102 (run B), title base 0x7ffe92520000; no pack, dump or capture stored in the repository
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); one title instance at a time under tools/game.lock
result: the front-end page pool is a static 58-slot table whose only initializer is skipped when a thread-local platform bit is unset; when it does run there is exactly one live page (id 243) with `+0x5f2`=1 but `+0x515`=0 and `+0x5e8`=0, and the setter chain `0x20b9d0 <- 0x20b9a0 <- 0x20b5e0` never fires, so no page-based movie launch is possible
title: Front-end page pool, its boot guard and the stream gate before Bink (#1371, #1372)

```text
native session: debugger attach after frame 100, breakpoints at 0x3a1934d, 0x20b5e0 and the Bink IAT
```
# Front-end page pool, its boot guard and the stream gate before Bink

Four earlier models of the intro movie were disproved at runtime (the movie
controller constructor flag, the manager at `0x7528458`, the `[[0x51b60]+8]`
global and the step at `0x2ef0e0`), and a capture from process start showed
`BinkOpenWithOptions`, `BinkSetWillLoop` and `BinkStartAsyncThread` never called
at all. The movie is therefore never opened; the 156-content/60-black cycle is
the front end animating while it waits. This document records the layer below
that: the front-end page pool and the one gate byte that stays clear.

## Static layout

- Page pool `0x149165b98` (RVA `0x9165b98`), **58 slots of `0x940` bytes**.
- Count `0x149187418` (RVA `0x9187418`); active flag `0x1491874b2` (RVA `0x91874b2`).
- Per frame `0x3a1aeb0` returns unless the flag is 1, then loop `0x3a1ac50`
  calls update `0x3a18620` for every slot in `[0, count)`. There is no
  current-page index; all live slots update every frame.
- Build path: `0x577f500(ecx=2)` runs `0x347140` per slot, then writes count=58
  and flag=1. Its callers are the boot chain `0x21b8960 -> 0x21b8b20` (mode 2)
  and the dispatcher `0x57780e0 -> 0x5778503`.
- The boot caller is guarded by a thread-local platform state
  (`[[gs:0x58]+idx*8] -> +0x12d8`: bit0 set, bit3 clear). When the bit is not
  set the guard lands on an `int3` and the pool never initializes.

## Two runs

Run A (60 s, frames 100-497): count=0, flag=0. The page loop never ran, so a
breakpoint at the page compare `0x3a1934d` had 0 hits while 10,139 loader INT3
hooks were passed through correctly. No page existed to sample.

Run B (frames 102-280): count=58, flag=1, page loop running, exactly one live
slot. Slot 0: page id at `+0x4c8` = `243`, `+0x694` = 1, `+0x5f2` = 1,
`+0x515` = 0, `+0x5e8` = 0, manager heap `0xd04055ae0`, player `+0x1c4`
1 -> 3 -> 5.

## The gate before the movie open

The loader path `0x3a19382` requires, immediately before calling the Bink open
helper:

- `byte[page+0x5f2] == 1` — page ready byte,
- `byte[page+0x515] == 1` — movie path registered,
- `byte[[page+8]+0x1c5] == 3` — movie state ready,

and the helper `0x199ef20` then requires `byte[asset+0x100] != 0` (asset loaded)
and a non-zero first byte of the open-name struct.

`page+0x5f2` is set (`0x4b42532` after the page action/script id `0x5b9eea14`,
and `0x1889620`). `page+0x515` and `page+0x5e8` are set only by `0x20b9d0`,
which is reached only through `0x20b9a0(id, asset)` and then the stream-entry
completion `0x20b5e0` (pump `0x20b048`). That attach never fires for the movie
asset.

## The queue path fails the same way

The player queue selects the open case by entry state 4 -> `0x442fc26` ->
helper `0x442ea70`, which bails at `[descriptor+0x100] == 0` (`0x442eb16`)
before `BinkOpenWithOptions` (`0x442ebe6`). `0x442fd00` then sets player
`+0x1c4 = 5`, so the failed open is hidden from the state machine.

## Interpretation

The blocker is upstream of Bink and upstream of the page: the movie asset's
stream completion is never delivered, so `page+0x515`/`+0x5e8` stay zero and the
asset-loaded byte stays zero on both paths. The account `PLAYER` row is
withheld by the same page readiness state, which is why the two reported
symptoms share one cause.

The next measurement is therefore not another object-graph model: it is the
pending-stream side. Run 486 already recorded 9,887,793 `E_PENDING` polls from
`StatusArray::IsComplete` against 344 completions, and the bounded
`CONTENT-PENDING` bookkeeping at `crates/riptide-loader/src/hle/dstorage.rs:592-648`
names the first 32 status indices that stay pending, with the enqueue offset and
size. That is issue #1263.

## Counters

| run | frames | pool count | flag | live pages | page id | `+0x694` | `+0x5f2` | `+0x515` | `+0x5e8` | player `+0x1c4` |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| A | 100-497 (60 s) | 0 | 0 | 0 | - | - | - | - | - | - |
| B | 102-280 | 58 | 1 | 1 | 243 | 1 | 1 | 0 | 0 | 1 -> 3 -> 5 |

| probe | hits |
| --- | --- |
| page compare `0x3a1934d` (run A, 90 s) | 0 |
| loader INT3 hooks passed through (run A) | 10,139 |
| `0x20b5e0` (stream-entry ready) | 0 |
| `BinkOpenWithOptions` / `BinkSetWillLoop` (from process start) | 0 / 0 |

The pool count differs between runs (0 and 58) because the boot guard is
intermittent, the same intermittent fault that produces the `INSERT-FAULT` at
title+`0x2215c35`.
