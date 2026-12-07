command: tools/run-bounded.ps1 -TimeoutSeconds 300 -RealDevice, title build 1.0.2.1, RIPTIDE_CONTENT_TRACE=1 RIPTIDE_PAGE_PROBE=1, providers XUser/XNetworking/XGameSave/VInput, pack pack-new-6.hsh
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); one title instance under tools/game.lock
result: no DStorage status index stays pending (17 tracked, still_pending=0 at 270 s) while the front-end page is ready yet stays `gate=no-path` for 1,500 frames, so the movie asset is never requested at all and the blocker is not a stuck read
title: The movie asset is never requested; DStorage has no stuck status index (#1263, #1371, #1372)

# The movie asset is never requested; DStorage has no stuck status index

Two diagnostics ran in the same title instance: the DStorage pending book that
issue #1263 asks for, and the new in-loader page-gate probe
(`RIPTIDE_PAGE_PROBE=1`), which reads the static page pool and every live page's
gate fields once per 60 frames.

## DStorage: no stuck request

`CONTENT-AGG` at the end of the run:

```
enqueues=9767 enqueue_err=0 submits=346 complete=[ok=346 pending=3749246 err=0]
```

The `pending` number is poll noise, not stuck work: `CONTENT-PENDING` tracked 17
distinct status entries (all `index=0`, all `mapped=true`, first pending frame
0-24) and `CONTENT-PENDING-SET at_s=270 tracked=17 suppressed=0
still_pending=0`.

Every enqueued status marker reached `S_OK` well before the end of the run, so
issue #1263's acceptance is met with a negative: there is no index that never
completes. The title's multi-million `IsComplete` calls are a spin loop over an
entry that does complete, not a dropped completion.

## The page gate

```
frame=60   count=58 flag=1 slot0 id=0          b5f2=0 b515=0 asset=0x0 load=0 gate=no-ready
frame=120  count=58 flag=1 slot0 id=1409750259 b5f2=1 b515=0 asset=0x0 load=0 gate=no-path
frame=1680 count=58 flag=1 slot0 id=1409750259 b5f2=1 b515=0 asset=0x0 load=0 gate=no-path
```

27 of 28 samples are identical: the pool initialised (count=58, flag=1), the page
became ready at frame 120, and `+0x515` and `+0x5e8` never moved. `asset` is
zero, so `asset+0x100` is meaningless.

## What that means

`+0x515` and `+0x5e8` are written only by `0x20b9d0`, reached through
`0x20b9a0(id, asset)` and the stream-entry completion `0x20b5e0`. Since neither
field ever changes, that chain is never entered: the movie asset is never
requested, so no read is issued, so there is nothing for DStorage to complete.

The blocker is therefore upstream of both the read and the Bink open: the
front-end page never registers a movie path even after it reports ready. That is
a single missing trigger, and the account `PLAYER` row is withheld by the same
page state.

## Open discrepancy

The live page's `+0x4c8` reads `1409750259` in this run, while an earlier capture
saw `243` in slot 0. Either `+0x4c8` is a page-type hash rather than the id, or a
different page occupies slot 0 at different times. The next probe scans all 58
slots instead of slot 0 to settle which page holds the movie gate.

## Slot scan (second run)

The probe now walks all 58 slots. In a second 300 s run (1,754 frames) the
answer is the same and sharper: **one** live slot, slot 0, for the whole run.

```
frame=60    count=58 flag=1 live=true slots=0
frame=120   slot=0 id=1409750259 b694=1 b5f2=1 b515=0 movie=0xd03ff7720 mstate=3 asset=0x0 gate=no-path
frame=1740  slot=0 id=1409750259 b694=1 b5f2=1 b515=0 movie=0xd03ff7720 mstate=3 asset=0x0 gate=no-path
```

Two facts follow. There is no second page hiding in another slot, so the earlier
`243` came from a different run state rather than a different slot. And the
movie object itself is ready (`mstate=3`), so the gate test
`[[page+8]+0x1c5]==3` passes; only `+0x515`/`+0x5e8` are missing. The movie
exists and waits for a path that is never registered.

## The registration gate (static, confirmed by capture)

The page update has two independent movie steps, and neither is the
registration:

- `0x3a18620` calls the open helper `0x18aa500` at `0x3a19382`, gated by
  `page+0x5f2==1 && page+0x515==1 && movie[+0x1c5]==3`.
- `0x20b9a0` (the register) needs `0x20b840(id,1,1)==2`, which needs
  `movie[+0x1c4]==9`, or `==6` with `page+0x5f2==1 && page+0x8ae!=0`.

Our movie has `+0x1c4=3` and `+0x1c5=3`; the page has `+0x8ae=0`. The
registration precondition is therefore false, `0x20b840` returns 1, no request
entry exists, `0x20b590` never runs (0 hits), there is no completion, `0x20b9a0`
never runs, and `+0x515` stays 0 - which keeps the open skipped in turn. The loop
is closed at the movie's own state, not at the page.

`+0x4c8` is a 32-bit page key, not an index: `0x39ccc50` compares
`[slot+0x4c8]==id` across the 58 slots and returns the slot index separately,
and `0x39cc4c0` matches eight fixed keys at `0xab42e40..0xab42e5c`. `0xF3` (243)
is a low key of the same field; `0x540714F3` is a full-width one.

## Correction: the descriptor is populated

A later in-process read of the same fields (300 s run, 1,994 frames, clean)
reverses the "empty descriptor" reading:

```
frame=30    defs=2  slots=0
frame=120   defs=2  slot=0 id=1409750259 b5f2=1 b515=0 movie=0x104250f60
            mstate(+0x1c5)=3  asset=0  d100(+0x798)=0x6D6D6F63 ("comm")
frame=1994  identical
```

The definition table already held both entries at frame 30, **before** the page
existed, and the page's descriptor now begins with the `common:/...` filename.
So the definition was applied, the `[desc+0x100]==0` bail does not apply in this
state, and the ordering hypothesis (page created before its definition arrived)
is disproved.

What remains is the state byte: `movie+0x1c4` stays 3 for the whole run, so the
3->4 enqueue path `0x3a18bd0 -> 0x442ee50 -> 0x20eebc0` never runs and the movie
task never executes. The next question is what calls `0x3a18bd0` and under which
gate.

## Counters

| metric | value |
| --- | --- |
| frames presented | 1,733 (last `D3D12-PRESENT frame=1733`, status 0) |
| pool count / flag | 58 / 1 from frame 60 |
| live pages sampled | 1 |
| samples at `gate=no-path` | 27 of 28 |
| DStorage enqueues / submits | 9,767 / 346 |
| status completions | 346 ok, 0 err |
| pending status entries at 270 s | 0 of 17 tracked |
| device removal / present failure | none |
