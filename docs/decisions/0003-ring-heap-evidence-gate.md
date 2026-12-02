# 0003: The ring heap contract comes from a second capture, not a guess

- Status: proposed; N2 is blocked until the evidence below exists
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Supersedes: -

## Context

The Zettrox map calls N2 "native ring heap placement". The reference tree has no
GPU submission-ring decoder and no ring-heap allocator; the word does not occur as a
memory structure, and the nearest allocators are host free-lists
(`docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md:148-160`). So there
is no spec to port.

What we do know, concretely:

- The title keeps a **ring of constants** in its 174 MB buffer at `0x34e10000`: one
  480-byte fill a frame, at a new place each time (`port.rs:15-16`,
  `host.rs:3697`). That is a ring, but it is a constants ring, not necessarily the
  whole submission ring.
- The title reserves **185 MB at `0x34310000`** as one 64 KiB-page reservation, splits
  it into five placeholders, allocates physical pages once, and maps them in order
  (`port.rs:5-14`). That is the shape of a rotating set of GPU-visible buffers, but
  the number alone does not prove a ring.
- The translator has a "staging ring" of its own. It is **ours**, not the title's; it
  must not be mistaken for the N2 object. (Maintainer report, 2026-12-02; recorded in
  `docs/journal.md`.)
- No code reads a title command ring or PM4 packets
  (`docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md:97-121`).

The honest position: the 185 MB figure is consistent with a ring of GPU-visible
buffers, and the constants ring is one confirmed ring inside it, but the layout,
period, wrap and fences are unknown. Building N2 from the number would be a guess
that N0 and N4 later pay for.

## Decision

**N2 stays blocked until a second capture shows the rotation.** We will not invent an
address layout from `0x34310000`, `0x34e10000`, or 185 MB.

The first N2 deliverable is a written contract derived from evidence:

1. address range and size of each rotating buffer;
2. the unit of rotation (page, 480-byte constant block, draw, submission);
3. the period and direction (frames or bytes per step);
4. the producer and consumer positions, and how the title publishes them;
5. the wrap rule and the fence/ownership handoff;
6. which pages alias, and which are ordinary streaming buffers;
7. the owner of each segment (title CPU, GPU, both).

Only after that contract exists do we write `riptide-mem` ring placement and a
synthetic producer/consumer test.

## What the second capture must show

The maintainer can produce this with the existing dump tool (`VICTORY_MEMORY_DUMP`
plus the `go` trigger). We need:

- **Same scene, same camera, same time of day, same build.** Standing still, so that
  ordinary streaming and animation are the only other writers.
- **At least two dumps a few seconds apart; three is better** (for example t0, t0+2 s,
  t0+4 s), each with its `pages.txt` frame number and the wall-clock offset.
- **A third dump with a known camera rotation or a known input**, if cheap. It
  separates a ring that advances with submissions from pages that change because the
  view changed.
- **The translator's XMem log for the same window**, if available: the
  `XMemVirtualAlloc` sizes/addresses and the `XMemMapPhysicalPages` calls, so the
  page diff can be tied to the title's own mapping calls.
- **No game run during another measurement.** Take the measurement lock first.

The dumps are title memory; they stay outside the repository. We will store only the
derived page/offset tables and the diff under `docs/evidence/`, with the dump paths
and commands that produced them.

## The analysis we will run

For each pair of dumps:

1. Intersect the page directories; classify pages as unchanged, changed, new, gone.
2. At 4 KiB granularity inside each changed page, build a change mask.
3. For each page, compute the change offset and stride across the dumps.
4. Look for a set of pages whose contents move by a fixed stride and period: a
   rotating window. Report its size, period, direction and the bytes that stay
   constant (headers, fences).
5. Check the constants ring at `0x34e10000` separately: a 480-byte fill at a new
   place each frame should show as a small rotating write inside a large buffer.
6. If no rotating set appears, stop and re-scope N2: the 185 MB pool may be ordinary
   GPU-visible buffers, and the "ring" in the map may mean the constants ring alone.

## Acceptance for N2 (unchanged in spirit, now evidence-gated)

- The contract above is written down, with the capture command and the diff that
  produced it.
- A synthetic producer/consumer test wraps the ring exactly as the contract says and
  the consumer sees every byte in order.
- The live path places the ring without a translator-side copy.
- `docs/ARCHITECTURE.md` gets the layout section, and `docs/STATUS.md` points at the
  evidence.

## What we need from the maintainer

- The dump folders and the scene/time/frame note, when the GPU benchmark is done and
  the machine is free.
- If the dumps are large, the `pages.txt` plus the changed pages are enough for the
  first pass; we can ask for full arenas only if the page-level diff is ambiguous.

## Revisit

If the second capture shows no rotation, this ADR is superseded by a narrower N2
definition (constants ring only), or N2 is merged into N1. If it shows a rotation, the
contract becomes the input to a new ADR for the ring implementation.
