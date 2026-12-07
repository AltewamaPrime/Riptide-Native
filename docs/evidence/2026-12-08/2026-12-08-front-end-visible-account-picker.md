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

## Next

1. A/B the scripted pad against no keys with the stable harness.
2. Retry `RIPTIDE_USER_EVENT=1` and `RIPTIDE_PLAYER_SHIM=1` now that the hook
   race is fixed, one variable per run, watching for a drawn row.
