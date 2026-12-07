command: tools/run-bounded.ps1 -TimeoutSeconds 120 -RealDevice with RIPTIDE_UI_MGR=1, RIPTIDE_UI_ALLOW=1 and (separately) RIPTIDE_CONSOLE_REG=1
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the scene manager and host exist but hold no entries; the entries are filtered by platform masks that come from the host registry's ConsoleMode, and forcing them through crashes the title in its own scene code at frame 20
title: The scene host is empty because of the platform masks (#1427)

```text
UI-MGR: manager=0xd0153a9a0 host=0xd01604a90 list0=0x0 list1=0x0
        mask18=0x41 mask1c=0x83 mask20=0x47
```

# The scene host is empty because of the platform masks

The front end draws a background and a bottom-right hint, and nothing else.
Every screen-dependent thing measured tonight is dead: the account widget init
`0x27edf20`, the tracker `0x27ee220`, the row update `0x27ee380` and the
per-screen update `0x5268650` all collected zero hits, while pad readings were
delivered.

## The manager runs and the host exists

`[0xabbeef0]` is the 0x28-byte scene manager and `[[0xabbeef0]+0x20]` its
0x550-byte host. Both are present and stable for the whole run, but the host's
two lists (`+0x450`, `+0x460`) are **zero**: no `platform:/data/gameconfig` entry
became a scene.

## Why: the platform masks

Init `0x2224350` loads `platform:/data/gameconfig` and keeps an entry only when
`(d0==0 || d0&0x41) and (d4==0 || d4&0x83) and (d8==0 || d8&mask20)`. The three
masks are `.data` words `0x7445f18/1c/20`, and our run holds `0x41`, `0x83`,
`0x47`.

They are derived from the **registry** value
`HKLM\Software\Microsoft\Windows NT\CurrentVersion\OEM\ConsoleMode`: `0x60`
yields `0x41/0x83/0x0B`, anything else `0x47`. A host PC has no such value, so
the third mask is `0x47`, and entries tagged bit `0x08` - which `0x0B` keeps and
`0x47` drops - are discarded.

## The two experiments that reached further

1. `RIPTIDE_CONSOLE_REG=1` answers the registry with `0x60`. Two consecutive
   boots then crashed before the first present, in title code, with a Breakpad
   dump: returning `0x60` also selects a console device path the loader cannot
   survive.
2. `RIPTIDE_UI_ALLOW=1` patches the filter `0x2224530` to `mov eax,1; ret`, so
   every entry survives without touching the device type. The title reached
   frame 20 and then crashed in its own scene code:

```
frame 5  +0x258e33a
frame 6  +0x1def3d3
frame 7  +0x275788a
frame 8  +0x275702b
frame 9  +0x2756eea
frame 10 +0x2756e47
frame 11 +0x2756dc9
```

So the screen pipeline is reachable, and what fails next is inside it: the scene
code at `0x2756dc9` and its callers. That is a different class of problem from
"the mask drops everything" - it says the loader is missing something the scene
path needs once entries pass.

## The text subsystem does initialise

A read-only probe corrects the earlier inference that the string table was never
built:

```
TEXT frame=660 text=0xd012ce1a0 pool=0xd01539ad0 count=1000
     table=0xd015a8010 s0=0x7ff8f2071560 s1=0x7ff8f2071460 s2=0x7ff8f2072808
```

`[0x764b3f0]` is live, the pool holds 1000 entries and the default-group strings
are non-null. So the crash under `RIPTIDE_UI_ALLOW` was caused by admitting
**every** entry - including scenes whose strings are not in the table - not by a
missing text init. That makes the correct fix the selective one: `mask20 = 0x0B`
so the console-tagged entries survive and the others do not.

## The mask is not the gate after all

`RIPTIDE_UI_MASK=1` patches the mask ctor to write the retail value, and the run
confirms it:

```
UI-MASK patched site=0x7ff8f0b3ffea -> 0x0B
UI-MGR frame=780 manager=0xd0153a9a0 host=0xd01604a90 list0=0x0 list1=0x0
        mask18=0x41 mask1c=0x83 mask20=0xb
```

The run reached frame 803 with no fault and the third mask was `0x0B` for the
whole run - and both host lists stayed **zero**. So the platform filter is not
what emptied the registry; the `gameconfig` load (`0x5b61000`, key string RVA
`0x6781365`) produced no entries to filter.

That retires the registry/mask theory. The next target is the load itself: what
`platform:/data/gameconfig` resolves to in our mounts and whether the section is
present and parsed.

## The storage mount is not it either

The storage provider `f4faf4d4` was missing from every run and is now served
(`RIPTIDE_STORAGE=1`, path `T:\`, 64 GiB quota). The `MISSING-QAPI` line for it
disappears - and the scene host lists stay **zero**.

A VFS mount-count probe was inconclusive: `[0x6846268]` resolves to
`0xd01596080` but the dword at `+0xc04` reads `32760` (`0x7FF8`), which is not a
count, so that offset is wrong or part of a pointer. The mount table needs the
static lane's exact structure before it can be read.

## State

Both experiments are gated and off by default (`RIPTIDE_CONSOLE_REG`,
`RIPTIDE_UI_ALLOW`); `RIPTIDE_UI_MGR` is read-only. The default boot is unchanged
and CI is green.

## The mount API is never called

Hooking the engine's mount/open API `0x2574a40` over a full run gives **zero
hits**, while the UI manager and its host exist and `[0x764e680]` (the mount-id
registry) reads 0.

That closes the chain:

```
platform: never mounted
  -> platform:/data/gameconfig (0x5b61000) returns status 0
  -> scene host lists stay zero
  -> no screen, no UI action translation, no account widget
```

Serving the storage provider and forcing the retail mask each changed nothing,
so neither is the mount source. The next question is why the boot platform init
`0x275f8d2` never reaches `0x2574a40` even though the UI boot itself runs.

## The mount callback is registered nowhere

`0x1d0ca90` (the mount callback) has **no static caller**: it registers itself
into the BSS table `0x77be560` through `0x2746960`, then calls `0x275f870`, which
formats `"platform:%s"` and calls the mount API `0x2574a40`. That table is zero,
so nothing ever dispatches the callback.

```
[0x77be560] = 0   (callback table empty)
[0x764e680] = 0   (mount-id registry empty)
0x2574a40   = 0 hits
```

Gate inside `0x275f870`: it needs a path containing `/` or `\` (`strchr` at
`0x275f8a7`/`0x275f8b9`); without one it returns at `0x275fd4a`. So even a
dispatched callback would mount nothing unless boot supplied a separator-bearing
root path.

The open question is the writer of `0x77be560` - the registration that should
happen at boot and does not.

## The registry is title code that never runs

`0x77be560` is the engine's mount/IO provider registry, appended by
`0x2746960(registry, descriptor, &0x77be560)`. Every writer passes that address:

```
0x1d0ca9f  mount callback 0x1d0ca90
0x1d5314e  thunk 0x1d53140 (descriptor 0x7455a30)
0x21b8fea / 0x21b90ca / 0x21b9135  inside 0x21b8f70..0x21b9168
```

All four containing functions have **no static caller or xref**: they run only
from a runtime-dispatched init list, and our boot never dispatches them. The
registry therefore stays empty and `platform:` is never mounted.

So the last wall is the engine's boot init dispatch - not the platform mask, not
the storage provider, and not a missing HLE call.

## Correction: the registry is populated, not empty

Hooking `0x2746960` (the registry append) gives **six** hits in a surviving run:

```
VFS-REGISTER n=0..5  rcx=0xd08cfe190  rdx=<descriptor>  r8=base+0x77be560
```

The descriptors include `base+0x7455a30`, the game-root thunk descriptor, so the
title does register its mount/IO providers. The earlier "registry empty" line in
this document was a misread: the table's first qword is not a pointer.

Still true: `0x275f870` (mount init) and `0x2574a40` (mount API) have zero hits,
and `0x1d0ca90` has no static pointer. The registry is filled but never consumed.

## Next

Dissect the `0x2756dc9` crash: the scene pipeline runs for the first time when
entries survive, and its first missing dependency is the next wall. That is a
much narrower target than the front end as a whole.
