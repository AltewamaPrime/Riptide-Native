# 0003: The ring heap contract comes from a camera-controlled capture, not a guess

- Status: proposed; N2 is blocked until the evidence below exists
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Supersedes: -
- Partially superseded by ADR 0004: the XMem call trace is the primary contract; this
  ADR's A/B/C snapshots are the geometry evidence. ADR 0004 also forbids a copy-based
  fallback.

## Context

The Zettrox map calls N2 "native ring heap placement". The reference tree has no GPU
submission-ring decoder and no ring-heap allocator; the word does not occur as a
memory structure, and the nearest allocators are host free-lists
(`docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md:148-160`). There is
no spec to port.

Two concrete objects exist, and they are **not the same thing**:

1. **The 185 MB reservation at `0x34310000`.** One `XMemVirtualAlloc` of five sizes
   together (kind `0x42000`: a reservation of 64 KiB pages, flags 7: graphics memory
   below 4 GiB), split into five placeholders, one `XMemAllocatePhysicalPages` for all
   their pages, and five `XMemMapPhysicalPages` in order. The whole reservation is one
   stretch of one section (`port.rs:5-14`). This is the leading candidate for the
   map's "185 MB ring heap placement (`NATIVE_RING_ORDER`)": it is a concrete,
   ordered, GPU-visible structure, and the size matches.
2. **The ring of constants at `0x34e10000`.** The title keeps one 480-byte fill a
   frame, at a new place each time, in the 174 MB buffer that is the last part of that
   reservation (`port.rs:15-16`, `host.rs:3697`). That is a ring, but it is a
   constants ring inside the larger object; it is not evidence that the whole 185 MB
   is a submission ring.

The translator also has a "staging ring" of its own. It is **ours**, not the title's;
it must not be mistaken for N2. (Maintainer report, 2026-12-02; recorded in
`docs/journal.md`.)

## Leading hypothesis (to confirm or kill)

**The 185 MB reservation at `0x34310000` is the ring heap; the constants ring at
`0x34e10000` is a different, smaller object inside it.**

Evidence for: the reservation is one ordered physical mapping of five placeholders
(`port.rs:5-14`); the size matches the map's 185 MB figure; the constants ring is
confirmed inside its last 174 MB.

What would kill it: the camera-controlled diff shows the reservation's pages change
with time and streaming, not with the camera; or the five placeholders are unrelated
allocations that happen to be contiguous; or the title never rotates through them.
In that case the 185 MB object is ordinary GPU-visible memory, and N2 is re-scoped to
the constants ring alone or merged into N1.

## The dump is one-shot per process

`memory.rs:1290` sets `self.dump.done = true`, and the trigger file is only read
while `done` is false. A multi-snapshot mode is a later convenience (~10 lines); N2's
acceptance must not depend on it. Therefore the capture is **three separate runs**,
each with its own folder:

| run | scene | when | purpose |
|---|---|---|---|
| A | same save, same spot, standing still | dump ~20 s after the world is drawn | baseline |
| B | identical to A | dump ~35 s | time/streaming drift |
| C | identical to A, then rotate the camera ~180° over 5 s | dump after the rotation | camera-driven set |

Each run writes its own `pages.txt` (a full page directory plus the walked/built
lines) and its own arenas.

**Standing still still streams.** In a ten-minute idle session the write-watch saw
90-1,100 pages a frame with no copy ready, and textures arriving continuously
(maintainer measurement, 2026-12-02). So A-vs-B contains streaming noise; a page that
changes in A and B is not evidence of a ring.

## The discriminator

For each pair of dumps:

1. Intersect the page directories; classify pages as unchanged, changed, new, gone.
2. At 4 KiB granularity inside each changed page, build a change mask.
3. Compute each page's change offset/stride across A, B and C.

Then:

- A page set that changes **with the camera (C) and not with time (A/B)** is the
  candidate ring.
- A page set that changes **with both** is streaming; reject it.
- A page set that changes **with time but not the camera** is streaming or
  time-driven, not the ring.
- The constants ring at `0x34e10000` is checked separately: a small rotating write
  inside a large buffer is expected and is not the whole answer.

**If the result is ambiguous, reject it.** Do not fit a stride to streaming noise. A
contract that cannot separate camera from time is not a contract.

## Acceptance for N2

- The contract is written down: address range and size of each rotating buffer; the
  unit (page, 480-byte constant block, draw, submission); period and direction; the
  producer/consumer positions and how the title publishes them; the wrap rule and
  fence/ownership handoff; which pages alias; and the owner of each segment.
- The A/B/C diff that produced it is under `docs/evidence/`, with the dump paths and
  the commands.
- A synthetic producer/consumer test wraps the ring exactly as the contract says and
  the consumer sees every byte in order.
- The live path places the ring without a translator-side copy.
- `docs/ARCHITECTURE.md` gets the layout section.

If the camera-controlled set does not appear, N2 is re-scoped (constants ring only)
or merged into N1; the programme does not force a ring.

## What we need from the maintainer

- Three folders (A, B, C), each from its own process, with the scene/time/frame note
  and the camera rotation described.
- The translator's XMem log for the same window, if available, so the page diff can
  be tied to the title's `XMemVirtualAlloc`/`XMemMapPhysicalPages` calls.
- The measurement lock held for each run; no run during the GPU benchmark.

The dumps are title memory; they stay outside the repository. We store only the
derived page/offset tables and the diff, with the dump paths and commands.

## Revisit

If C shows the 185 MB reservation rotating, this ADR feeds a new ADR for the ring
implementation. If it does not, the leading hypothesis is dead and N2 changes shape.
A re-scope to the constants ring alone, or a merge into N1, is allowed. A copy-based
fallback is not: ADR 0004 makes placement core and allows a copy path only as a
temporary, off-by-default debugging mode.
