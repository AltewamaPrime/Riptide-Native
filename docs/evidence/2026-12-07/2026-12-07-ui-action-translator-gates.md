command: static analysis of the title image; no run and no debugger
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the pad-to-action-id translator exists at 0x5268e20 and is gated by five state bytes; no loader value can open the gate, and the account page's binding id exists only in content
title: The UI action translator, its five gates, and why presses change nothing

```text
static: 0x5268e20 (mask -> action ids), callers 0x5268ce0 -> 0x5268890 -> 0x5268650
gate:   [ctx+0x42c]==1, [ctx+0x434]==1, [ctx+0x438]==1, device[+0x63]&2, [0x8011520]==1
```

# The UI action translator, its five gates, and why presses change nothing

Our gamepad path works: the title calls `GetCurrentReading`, and presses are
delivered (`get-gamepad-state` shows `0x20` for Y, `0x4` for A). No screen
reacts. This document records where that stops.

## The translator

- `0x5268e20` turns a 32-bit logical button mask into action ids read from the
  binding object at `ctx+0xcc..+0x134`, and emits them to `sink+0x50` through
  `0x42fa70`/`0x42f450`/`0x42f410`.
- Its only caller is `0x5268ce0` (flush), tail-called by `0x5268890`, which also
  emits the analog action ids `0xad2b14ce`, `0x7e68c088`, `0x30033d0c`.
- `0x5268890` runs from `0x5268650` (per frame) and `0x30a433b`.

## The gates

`0x5268890` returns immediately unless `[ctx+0x42c] == 1`. `0x5268650` adds
`[ctx+0x434] == 1`, `[ctx+0x438] == 1`, device `[+0x63] & 2`, and the device-kind
byte `[0x8011520] == 1` for its branch.

`[ctx+0x42c]` is set by the UI activation path at `0x11b05cf`
(`mov byte [ctx+0x42c], 1`), i.e. by a focused/open screen, not by the pad.

## The account page's binding

The title-side page list is built at `0x27ced00` (linked entries `0x78ace30` and
`0x78ace40`, account getter `0x583e280`). The only literal in that entry's init
is `0x1b0b0e07` (`0x27cf0b9`), which is referenced nowhere else in the image. No
action id that opens the account page exists in title code: as with the row ids
(`0x69b5b5b`, `0x4b5e6bca`, `0xbba288ab`), the menu binding is content-side.

## The screen update never runs

`RIPTIDE_UI_HOOK` hooks `0x5268650`, the per-screen update that receives the
screen object in `rcx`. Over 685 frames with the scripted Y/A cycle: **zero
hits**. There is no screen object to update, so the translator cannot run
regardless of the gates, and no pad press can become an action id.

This is the same absence as the account widget: account init `0x27edf20`,
tracker `0x27ee220`, row `0x27ee380` and screen update `0x5268650` all collect
zero hits in the same runs where pad readings are delivered.

## The scene host is empty

`RIPTIDE_UI_MGR` reads the manager and the host it clones config entries into:

```
UI-MGR frame=660 manager=0xd0153a9a0 host=0xd01604a90
        list0=0x0 list1=0x0 mask18=0x41 mask1c=0x83 mask20=0x47
```

Manager and host both exist and are stable for the run, but **both host lists are
zero**: no `platform:/data/gameconfig` entry became a scene. The platform masks
the filter compares (`0x7445f18/1c/20`) read `0x41`, `0x83`, `0x47`.

So the front end is not missing a screen *object* at the top; it is missing every
screen *entry*. The gap is between the `gameconfig` load (`0x5b61000`) and the
clone (`0x1994630`), i.e. either the load returns nothing or the mask predicate
`0x2224530` drops the entries.

## Consequence

A loader can supply the pad reading but cannot open the UI gate or invent the
content binding. The remaining path is front-end state and content, not another
HLE value. The five gates are the next measurement: if one is zero in our runs,
the front end never activates the screen that would translate a press; if all are
one, the binding table is empty and the content load is the gap.

## Counters

| site | role |
| --- | --- |
| `0x5268e20` | mask to action ids |
| `0x5268890` / `0x5268650` | per-frame emitters |
| `0x11b05cf` | sets the UI activation byte |
| `0x27ced00` | page-list build |
| `0x1b0b0e07` | the account entry's only literal |
