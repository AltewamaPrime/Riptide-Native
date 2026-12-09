command: live runs of the retail title through the loader with RIPTIDE_UI_HOOK wire probes, RIPTIDE_UI_MGR dumps and the scripted pad; static reads of 0x27ed400 and the XUser gamepad provider
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the gameconfig pages clone into the host and the account row widget is built, but the row is never initialised or ticked and the title reads the pad without routing it
title: The UI host clones and the row is built, but nothing ticks it

```text
uiclone        0x2224350   1 hit
uihost-insert  0x1994630   3 hits   host=0xd01604af0
acct-factory   0x5b1f6a0   1 hit    row widget built
acct-init      0x27edf20   0 hits
ui-update      0x5268650   0 hits
get-gamepad-state            buttons=0x4 (A) and 0x20 (Y), scripted, read by the title
```

# The UI host clones and the row is built, but nothing ticks it

## The clone does run

`0x2224350` loads gameconfig, walks the container, filters at `0x2224530`
and clones survivors through `0x1994630` into the host at `[manager+0x20]`.
Both links fire:

```text
UI-WIRE n=0 site=uiclone       rcx=0xd0153a9a0
UI-WIRE n=0..2 site=uihost-insert rcx=0xd01604af0 rdx=0xd01606190 / 0xd01682340 / 0xd0169d7d0
```

Three page entries land in the host, so the gameconfig path is not the
problem and the host is populated.

## The row is built and then never initialised

The account row factory `0x5b1f6a0` (0x88-byte widget, vtable `0x62ec3c0`)
runs once:

```text
HOOK acct-factory rip=...game_scarlett_master.exe+0x5b1f6a0 rcx=0xd014f4e00
```

Its slot 26 `0x27ed400` is the only static caller of the row init `0x27edf20`,
and that slot is reached through the vtable (`0x62ec490`) - nothing calls it
directly. In the same run `0x27edf20` still collects zero hits, and the
per-screen update `0x5268650` collects zero hits as well. So the widget exists
and the page never ticks its children.

`0x27ed400` itself gates the init on two fields of a resolved widget:

```text
cmp qword [rcx+0x4b8], 0
je  0x27ed44e            ; still falls through to the call
cmp qword [rcx+0x4c0], 0
jne 0x27ed48a            ; the init
```

Both paths reach `0x27ed48a`, so the gate is not what stops the init - the
slot is simply never dispatched.

## The pad is delivered and read, and still not routed

The scripted pad presses `Y` for 2 s, then `A` for 2 s, repeating. The title
polls and reads them:

```text
VINPUT get-gamepad-state n=150 buttons=0x4
VINPUT get-gamepad-state n=250 buttons=0x20
```

`RIPTIDE_VINPUT_UINAV=gamepad` changes nothing observable (the run still ends
at frame 109 with no screen update), so the UI-navigation state is not the
missing channel.

## Host list offsets were wrong again

`UI-MGR` still prints `list0=0x0 list1=0x0` at `+0x450`/`+0x460` in a run
where three entries were inserted. The dump shows the host's first 16 qwords
are packed 32-bit pairs, not pointers, so those offsets do not address a list
head. The insert is real; the read offsets are not.

## Two providers still answer nothing

```text
MISSING-QAPI provider=03f0fe74-fdd9-4e5c-b630-f9339c47acc5 iid=35f07670-706e-4bfb-9476-090798c5ebf3
MISSING-QAPI provider=3e241977-6237-41e9-8559-102c2d9983f1 iid=d722b373-8c4d-4692-9e51-d6ad9b37aa7d
```

Both GUID pairs live in the title's `.rdata` and have no adjacent name
string. Whether the front end needs either is not established.

## Next

1. Find what dispatches a widget's vtable slot after the page is built - the
   page open/route that selects one of the three host entries.
2. Name the two unserved providers from their call sites (`+0x55de08c`) rather
   than from the GUID bytes.
3. Re-read the host lists at offsets taken from the insert (print the object
   the insert stores into and the field it updates).
