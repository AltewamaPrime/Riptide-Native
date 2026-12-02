# 0010: The storage factory is a boot instrument until I/O is real

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0009 (input object), ADR 0008 (dynamic dependencies)

## Context

Live run 5 (`docs/evidence/2026-12-02/2026-12-02-loader-live-5.md`) called
`XCRDAPI.dll!DStorageGetFactory` from `game_scarlett_master.exe+0x1d8e4f5`. The import
trap returned `E_NOTIMPL` and a null factory; the title checked both at
`+0x1d8e4fc..+0x1d8e503` and asserted at `+0x1d8e505`. The next instruction after a
successful create calls factory vtable `+0x40` with `0x02000000`, which the translator's
table identifies as `SetStagingBufferSize`.

`DStorageGetFactory` cannot honestly fail while the title is alive: the title treats a
failed create or a null factory as fatal. But the full DirectStorage path (files,
status arrays, queues, decompression, I/O) is N2/N4 work. Implementing it now would mix
a boot requirement with the streaming architecture.

## Decision

### 1. Factory creation succeeds with a real COM object

`DStorageGetFactory(iid, out)` accepts the factory IID
`{62959d11-d45f-4884-a0a3-f7862ea243ae}`, returns `S_OK`, and writes a static object
whose first word is a 16-slot table matching the console factory. `QueryInterface`
clears its out pointer, logs the IID and returns `E_NOINTERFACE`; `AddRef` returns 1;
`Release` returns 0. An unknown IID is logged and returns `E_NOINTERFACE`.

`SetStagingBufferSize(size)` is real: it records the value in an atomic and returns
`S_OK`. It configures memory only; it performs no I/O.

### 2. Every I/O method fails by name

`OpenFile`, `CreateStatusArray`, `CreateQueue`, CPU-affinity/debug setters and the
legacy queue slot log

```text
MISSING-DSTORAGE <method> from <module>+0x<rva> -> <failure>
```

once per method and return `E_NOTIMPL` or zero. No file, queue, status array or
completion is fabricated.

### 3. Instrument, not architecture

The factory exists to pass the create check and to name the first storage method the
title uses. It is not the streaming layer: N2/N4 own placement, queues and decompression.
Each slot is replaced when a live run names it; the table is deleted when the real
factory lands.

### 4. Failure stays loud

No `S_OK` is returned from a method whose work did not happen. `SetStagingBufferSize` is
the only method that succeeds, because recording a size is the whole contract.

## Consequences

- Run 6 gets past factory creation and `SetStagingBufferSize`, then names the first real
  storage call (likely `OpenFile` or `CreateQueue`) or another assert.
- `XCRDAPI.dll!DStorageGetFactory` moves from missing to HLE with a signature claim.
- The streaming work remains N2/N4 and is not implied by this object.

## What run 6 decides

The factory object is the boundary between "boot instrument" and "streaming". Run 6
tells us which side we are on:

- **If `OpenFile` or `CreateQueue` is named**, storage stops being a boot instrument.
  DirectStorage is how the title streams its assets (BCPack), so the next work is a real
  path: file open, queue creation and eventually the compression decompressor. That is
  its own milestone, not a continuation of the loader's trap chain. The translator's
  `victory-gpu` DirectStorage/BCPack coverage is the reference; the title's own I/O must
  still be owned here. "The factory exists" and "assets stream" are months apart; the
  milestone must say so.
- **If the assert moves without naming a storage method**, the factory object alone was
  enough at this point. Record that fact: the title proceeds further than the create
  check without streaming, and storage stays deferred behind the real streaming
  milestone.

Neither branch permits a fabricated file, queue, status array or completion. A fake
completion would look like progress and poison every later storage result.

## Outcome of run 6

Run 6 (`docs/evidence/2026-12-02/2026-12-02-loader-live-6.md`) took the second branch:
the factory returned `S_OK`, `SetStagingBufferSize` was accepted, **no storage method was
named**, and the assert moved to title RVA `0x2237178`. The factory object alone was
enough at this point. Storage remains a deferred milestone; no file, queue, status array
or completion exists. The next storage work waits for a run that names a storage method.

## Rejected hypothesis: the QAPI area registry (2026-12-02)

The `+0x2237178` lookup was initially suspected to be the registry of runtime areas:
`[rcx+0xc04]` a count, entries of 0x100 bytes, and a zero count because every
`QueryApiImpl` returned `NOT_SUPPORTED`. This was **wrong** and is recorded so it is not
repeated:

- `0x643cd0` is a TLS getter, not a QAPI registry.
- `0x643c90` tests `/`, `\`, `:`; `0x968480` parses drive/UNC prefixes and hashes them.
- The key at `0x678d1bb` contains UTF-16 `D:\LocalDumps`.
- None of the five QAPI GUIDs is passed to `0x56eb10`.

The lookup is a **virtual path/mount resolver**. The QAPI pairs remain a map, not an
explanation for this assert. Evidence: `2026-12-02-loader-live-7.md`.

## Run 8: OpenFile is named; storage is a real milestone now

Live run 8 (`docs/evidence/2026-12-02/2026-12-02-loader-live-8.md`) installed the fixed
`G:`/`T:` mounts and called `DStorageGetFactory`'s **`OpenFile`** for the first time
(caller `game_scarlett_master.exe+0x28c8c21`). The failure was tolerated, but the assert
did not move.

Per this ADR's first branch, naming `OpenFile` means storage is no longer just a boot
instrument. A real DirectStorage path (file open, queue, BCPack decompression) is now
its own milestone, not a continuation of the trap chain. It is **not implemented**: no
file, queue, status array or completion is fabricated, and the title's tolerance of the
failure does not make it a success. The next storage work starts with what `OpenFile`
was asked to open and why the title continues without it.

## Run 9: six QAPI pairs, still tolerated

Live run 9 (`docs/evidence/2026-12-02/2026-12-02-loader-live-9.md`) added a sixth pair,
`b884675d-b738-4a9c-815d-9a9a1e0c6c9b` (provider == iid), alongside the five from run 4.
All six are `NOT_SUPPORTED` and were tolerated. None is the failing path lookup:
that lookup is `appdata0.rpf` under `D:\LocalDumps` (ADR 0011). The six-pair table is
kept in the run-9 evidence as the map for the runtime-area layer; no area is implemented
on speculation.

## Run 10: OpenFile implemented; queues/reads still missing

Live run 10 (`docs/evidence/2026-12-02/2026-12-02-loader-live-10.md`) showed
`GetFileAttributesW("G:\\appdata0.rpf")` succeeding and `OpenFile` failing. The path is
correct; storage was the blocker. Factory slot 4 now opens the host file for reading and
returns a real file object: `IUnknown` is real, `Release` closes the handle, and the
remaining file methods are named failures. No queue, read or decompression is
implemented or faked. `CreateQueue`/`File.GetFileInfo` are the next named surfaces.

## Run 11: OpenFile works; no queue yet

Live run 11 (`docs/evidence/2026-12-02/2026-12-02-loader-live-11.md`) opened
`G:\appdata0.rpf` and the rest of the RPF set through the real file object, then moved to
device creation. No `MISSING-DSTORAGE` method was named. The storage area QAPI pair
`f4faf4d4…/41a4e10c…` (the translator's storage provider) appeared and was tolerated;
the title used `CreateFileW` instead. Storage remains queued/decompression-deferred until
a run names a queue/read method; nothing is fabricated.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-5.md` (call path, assert site).
- `victory-hle/src/modules/dstorage.rs:38-64` (factory IID and create),
  `:258-275` (factory vtable order).
- `crates/riptide-loader/src/hle/dstorage.rs`.
