command: a real-device run with RIPTIDE_PRESENT_WINDOW=1, the scripted pad and the account hooks, screenshotted from the desktop while it ran
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the harness now survives (2888 frames, no dump) and the present window shows the front end's account-picker screen; the PLAYER row is still absent
title: The front end is visible and stable: the account-picker screen, no PLAYER row

```text
run                  2888 presents, 26239 draws, no dump, no exception
present window       "Riptide present", dark screen, "ACCOUNT PICKER" prompt bottom-right
account row          acct-init and acct-row fire; nothing is drawn for it
```

# The front end is visible and stable: the account-picker screen, no PLAYER row

## The harness survives now

After the per-thread hook fix (`restore_hook` no longer shares one pending site
between threads), a 420 s real-device run reaches 2888 presents with 26239 draws
and produces no dump and no first-chance record. Before the fix the same
configuration ended between frame 105 and 1560 with `0x80000004` at a hooked site.

## What the screen actually shows

Screenshots taken at 110 s and 180 s of a live run show the loader's own
window, `Riptide present`:

- a nearly black, dark-blue background filling the client area;
- at the bottom right a button legend reading `ACCOUNT PICKER` with the
  gamepad button glyph;
- nothing else: no title menu, no `PLAYER` row.

This matches the report from the hands-on test exactly ("at the menu with the Y
thing, still no A").

## Why the earlier captures were white

They were taken without `RIPTIDE_PRESENT_WINDOW=1`, so they photographed the
title's own window. The loader intercepts the title's `Present`, so that window
is never painted and stays white while the loader's window shows the content.
Two window sets exist in the process: the title creates several single-letter
windows (`A` visible, `R`/`D`/`M` hidden) and the loader creates
`Riptide present`.

## The account row is built and not drawn

`acct-init` and `acct-row` fire in these runs, so the widget exists and is
updated. It is not visible on the account-picker screen. Two candidate causes
remain, both already flagged in the loader:

- the picker builds a row only for a local slot whose handle is non-zero, and
  the title's own arrival path does not store the handle for us
  (`shim_player_slot`, `RIPTIDE_PLAYER_SHIM`);
- the signed-in change event is never delivered (`RIPTIDE_USER_EVENT` is off by
  default because invoking the callback used to fault - a fault that may have
  been the hook race fixed in this same run).

## The pad does not drive the row, and both account levers kill the title

A/B against the scripted pad, same configuration, 260 s each:

```text
with the scripted Y/A cycle   12 ACCT-HIT, 0 ui-update
RIPTIDE_VINPUT_NOKEYS=1       12 ACCT-HIT, 0 ui-update
```

So the row is built and updated whether or not anything is pressed, and pressing
changes nothing observable on the account-picker screen.

Both loader switches aimed at the row are harmful on this title:

```text
RIPTIDE_PLAYER_SHIM=1   AV at frame 111, rip +0x2215c35, write to 0
RIPTIDE_USER_EVENT=1    dies at frame 19, before the row is built
```

The slot the shim writes (`0x9ab3020 + 0x2a8`, offsets +8/+0x10/+0x24/+0x9c) is
therefore not the picker's slot layout, and the change callback cannot be
invoked from a frame tick. Both are withdrawn as approaches.

## Two providers stay unserved

```text
MISSING-QAPI provider=03f0fe74-fdd9-4e5c-b630-f9339c47acc5 iid=35f07670-... 
MISSING-QAPI provider=3e241977-6237-41e9-8559-102c2d9983f1 iid=d722b373-...
```

The first is queried at `0x55dce37`: provider GUID at `0x5f41020`, interface id
at `0x5f41030`, and the interface's slot `+0x20` is called at `0x55dce51`. The
wrapper `0x55de048` is the generic QueryApi path that logs the miss. Neither
GUID appears in either reference implementation, so they are specific to this
2026 title.

## The row is never populated, and the device interface is unused

Hooking the row container's setters (`0x2391b70` name, `0x2391c60`
visible/focus) over a 1309-frame run:

```text
ROW row-name     0 hits
ROW row-visible  0 hits
ACCT             12 hits
```

So the widget exists and is updated, but nothing ever sets its name or its
visibility: the account page that owns it is never laid out. That is consistent
with the visible screen being the picker, not the account page.

The user/device association is not the gate either. The reference serves it
(`DEVICE_IID` `0cc6a956-e7e1-4fdf-9341-9d5da649ebc8`, `find_for_device` at
`0x18`, answering `USER_NOT_FOUND`); our loader served nothing at all. It now
serves the interface with `find_for_device` answering the signed-in user behind
`RIPTIDE_USER_DEVICE=1` (two tests), but a run with it enabled produced **no
`find-for-device` call at all** - this title never queries the interface, so it
is not the gate and stays off by default.

`RIPTIDE_USER_STATE=1` (signed in to Xbox Live) produced no visible change, but
the capture landed on a black frame: the picker legend blinks, so that
experiment needs matched-time captures rather than a single shot.

## Focus is not the gate

The title's own window (`A`, 1940x1100) never becomes foreground on its own:
`SetForegroundWindow` returns false. Forcing it with `AttachThreadInput`
succeeds (`foreground = 6882558`, held for 20 s), and the result is that the
*title's* window is white while the loader's `Riptide present` window is the one
that shows the front end. Account hits stay at 12 and the picker does not
advance.

So neither the title's window nor its focus state drives the picker, and
foreground focus is not what the front end is waiting for.

## The title asks for a silent add, and reads the pad in two layers

`XUserAddAsync`'s options argument had been ignored. Logged, on the first call:

```text
XUSER add-async first call -> offline user options=0x1
XUSER add-result hr=0x0 user=0x2c6b19de2c0
```

`0x1` is the silent default-user add, so the title is **not** asking the platform
to show a picker at that point; the on-screen prompt is a later decision by the
front end, not a failed picker request.

The pad, meanwhile, is read at two distinct places, both through the reading's
slot `+0xb0`:

```text
0x6aedaa  <- 0x6aebb6 <- 0x539576 <- 0x538a06 <- 0x22347ee
0x7a425b  <- 0x7a4107 <- 0xa1c286 <- 0xa1c229 <- 0x22347e9
```

`0x22347ee`/`0x22347e9` are the shared import thunk, so the two callers are
different title input layers. The second accumulates the buttons (`or edi,
[rsp+0x30]`) beside the analog axes, so input aggregation happens; what never
happens is the dispatch into an active screen.

## Next

1. A/B the scripted pad against no keys with the stable harness.
2. Retry `RIPTIDE_USER_EVENT=1` and `RIPTIDE_PLAYER_SHIM=1` now that the hook
   race is fixed, one variable per run, watching for a drawn row.
