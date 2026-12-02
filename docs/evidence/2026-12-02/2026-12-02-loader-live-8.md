# Live loader run 8: G:/T: mounted; assert does not move, OpenFile named

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-8`
- Runner: `sha256=FD266DA9B7A63AA7AFAD1250D064873617569592B658AD4471C8D45D57CBAD51`

## Mounts

```text
virtual drive mounted drive=G: root=C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1
virtual drive mounted drive=T: root=C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-8\temp
```

Both probes passed; entry ran.

## First failure

Same site and same output as run 7:

```text
BREAKPOINT rip=0x7ff8cbdd7178 game_scarlett_master.exe+0x2237178
BREAKPOINT rsi=0xd01539b00 owner=private/heap
BREAKPOINT rsi+0xc=0x0 ZERO
BREAKPOINT [rsi]=0x0 vtable_owner=None
```

The full path was **not recovered** by run 8's stack scan; it found no path-like string.
The assert site did not move, so we cannot claim the `D:\LocalDumps` lookup changed
based on this run. What did change is boot activity before the assert.

## New before the assert

```text
MISSING-DSTORAGE OpenFile from game_scarlett_master.exe+0x28c8c21 -> failure
MISSING-QAPI provider=b884675d-b738-4a9c-815d-9a9a1e0c6c9b iid=same from +0x55de08c -> NOT_SUPPORTED
```

A sixth QAPI pair appeared, and `DStorageGetFactory`'s `OpenFile` was called for the
first time. Its failure was tolerated long enough to reach the same assert. Per ADR
0010, naming `OpenFile` changes storage from a boot instrument to its own milestone;
it is not implemented and no file, queue or completion is faked.

## Answers to the run-8 questions

1. **Did the lookup change?** The assert site and output did not; the full path was not
   recovered, so the path itself is not yet known. The mounts changed activity
   (`OpenFile`, sixth QAPI pair) but not the failing site.
2. **If it moved, where?** It did not move; no new path could be logged.
3. **If it did not move, next offline step:** the mount-table producer. The translator's
   roots come from its platform layer; the title's path cache starts empty. Also
   identify what `OpenFile` was asked to open, since that is now a named storage
   surface.

No `D:\LocalDumps` directory was created and `+0xc` was not written.

## Instrumentation improved after the run

The VEH now scans the stack (0x4000), every general register (0x200 each), and the two
key buffers (`0x74539f6`, `0x678d1bb`) for UTF-16 **and ASCII** path-like strings, so
the next run can log the full path rather than only the key. It still passes the
exception on unchanged.

## Parsed and bound

```text
runner sha256=FD266DA9B7A63AA7AFAD1250D064873617569592B658AD4471C8D45D57CBAD51
mode: entry
parsed: base=0x7ff8c9ba0000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=23 host=470 title=72 missing=22
traps bound: 22
```

## Next

Run 9 with the expanded path scan, to answer "where to" if the lookup moved, or confirm
the same path; then take the mount producer apart. No run without approval. No
directory, no `+0xc`, no fabricated `OpenFile`.
