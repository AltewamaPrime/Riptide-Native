command: tools/run-bounded.ps1 -TimeoutSeconds 160-200 -RealDevice, title 1.0.2.1, pack pack-new-6.hsh, providers XUser/XNetworking/XGameSave/VInput, diagnostics RIPTIDE_PAGE_PROBE / RIPTIDE_ACCOUNT_PROBE / RIPTIDE_ROW_PROBE / RIPTIDE_PRESENT_DUMP_AT
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); one title instance under tools/game.lock
result: the front end is the account screen; its row node exists and is empty (id 0, name empty); serving XPackage, matching the reference XUID, setting the mode CVar and the platform ready flag do not populate it, and a forced provider attach links the facade without changing the row
title: The account row exists and is empty; what the measurements rule out (#1372)

# The account row exists and is empty

The reference implementation (VIctory, and its better-running fork larp) plays the
whole game on this binary. With the native loader the front end renders a dark
screen with a bottom-right hint, `ACCOUNT PICKER` plus a Y button, and no rows.
Pressing A does nothing, which is correct for a list with no entries.

## What the screen actually is

A one-shot present dump (`RIPTIDE_PRESENT_DUMP_AT`) at frame 900 is a uniform
`(32,32,44)` field with only the `ACCOUNT PICKER` hint and a Y glyph; frame 610
of the same run is pure black. The bottom-right label is a **button hint**, not a
title: the front end is asking for input, and the earlier "156 content / 60 black"
cycle is this screen redrawing.

## The row node

`RIPTIDE_ROW_PROBE` reads the static row at `0xaad5e70` every 60 frames:

```
ROW-PROBE frame=60  armed=1 done=0 id=0x0 gate=112 pending=225/193 checked=152 mode=0 pid=0x0 pflag=0 name=""
```

`armed=1` and `done=0`: the row is armed and never completes. The account id is
zero, the pending id and flag are zero, and the name at `0x78ace58` is empty.
The row is built and has nothing to show, so this is a data-supply failure rather
than a missing element.

## Ruled out by measurement

| change | result |
| --- | --- |
| XUID `0x0001…` -> `0x0009…` (the reference value) | no change to the screen or the row |
| `XPackage` served (was `MISSING-QAPI` every run) | query now answered; no change |
| `XStore` | the title never queries `0dd112ac…`; not on this path |
| mode CVar `0x99aa5d0 = 3` at frame 40 | facade `impl` stays 0 through frame 960 |
| platform ready `byte[0x98489c0] = 1` at frame 40 (platform-owned) | still `impl = 0`; the title's refresh path is not reached |
| forced attach (`0x3ec39e0` + `0x40eb410`) | links the facade and `impl` reads back live (`0xd1967aae0`), yet the row probe shows `id=0` and `name=""` before and after — the facade does not feed the row |
| Y and A presses | delivered (`get-gamepad-state 0x20`, `0x4`); A with no row does nothing |

## Gates and ownership

- `0x6c31b50` (account mode/state 0..3) is written only by the title's setter
  `0x3dca480`, from `[account+0xa0]` via `0x2207680`.
- `0x98489c0` (platform ready) is platform-owned: the image only ever clears it.
- `0x98482b8 + mode*0x150 + 0x144` bit 4 is the user's signed-in bit, set from
  the XUser result path or a seed.
- The refresh callback `0x40eb210` takes an **event index** at `[rdx+0xc]`;
  event 5 reaches the attach only when the mode CVar selects 3.

Writing the CVar and the ready flag is not enough because nothing invokes the
refresh callback in our run, and a linked facade does not fill the row either.

## Consequence

The next target is the writer of the row's account id and name — what stores the
XUID/gamertag into `0xaad5e70`'s fields and the `0x78ace58` global — not the
facade. That writer is title code, so the question is which platform response it
consumes.

## Further negatives, same night

| change | result |
| --- | --- |
| `XUserGetState` served as 1 (`SignedInToLive`) via `RIPTIDE_USER_STATE` | the title **never calls GetState**; `0x388490` bit `0x02` stays clear |
| user handle written into local-player slot 0 (`RIPTIDE_PLAYER_SHIM`) | row id stays 0, name stays empty |
| `0x388490` / `0x98489c8` read in the row probe | `0x00000be9` (bit `0x02` clear) / `0` |

The title queries the provider, registers a change callback, calls AddAsync, gets
the result handle and calls GetId — and stops there. It never asks our object for
state or gamertag, so the manager's sign-in slot does not reach this object.

## Completion timing is not it

`RIPTIDE_USER_SYNC=1` completes `XUserAddAsync` at BEGIN, as the reference does
(the log shows `add-provider op=0`, then `op=2`/`op=4` and `add-result`, with no
worker phase). The row still reads `id=0`, `name=""`, `uf` bit `0x02` clear at
frame 600, and `GetState`/`GetGamertag` are still never called.

So the title's cached sign-in state is not fed by the completion's timing, by
`GetState`, by the handle identity, by the facade, or by any provider we serve.

## The signed-in bit alone does not move the row

The native lane resolved the real flag (my earlier `0x388490` was a `.text`
thunk, so the probe had been printing code bytes):

```
idx    = [0x6c31b50] & 3
record = 0x98482b8 + idx*0x150
flag   = byte[record + 0x144] & 0x02
gate   = byte[0x98489c0]
```

`RIPTIDE_ROW_SEED` set the bit and the id the tracker is said to read:

```
ROW-SEED frame=120 idx=3 flags=0xe0->0xe2
[0x98489c8] = 0x9000000000001
ROW-PROBE frame=720 ... pid=0x0 pflag=0 sid=0x9000000000001
```

The tracker's pending id and flag stay 0 and the row stays empty, so the id on
the signed-in branch is not the plain u64 at `0x98489c8`:
`0x220ee70 -> 0x12b7e30 -> 0x420350(&0x98489c8)` must produce it another way.

## The supplier never runs

`RIPTIDE_ACCT_HOOK` hooks `0x27ee220` (tracker poll) and `0x27ee380` (row
update). A full run to frame 703, with the signed-in bit and the id seeded, gave
**zero hits** on both. Statically `0x27ee220` has no direct caller: its address is
slot 12 of a vtable at `.rdata 0x62ec508`, table start `0x62ec4a8`, a cluster of
account functions. The object that owns that table is never constructed here.

So the row is not fed badly - nothing feeds it. The visible screen's entries come
from a different structure, the local-player table at `manager+0x2a8` (four slots
of `0xa0`, qualifying on an XUser handle at `+8` or a device count at `+0x24`),
which `RIPTIDE_PLAYER_TRACE` dumps.

## The sign-in chain

```
row id/name <- tracker 0x27ee2a0
  -> signed-in branch only when 0x388490 bit 0x02 is set
  -> user fill 0x1b13380 returns 0 because 0x1b13400 returns 0
  -> 0x1b13400: call 0x502b2e0 -> service registry 0x98c0f20
     -> [registry+0x40] user service -> call [vtable+0x28] (sign-in state)
     -> test al; je -> return 0
```

The service registry is built at `0x3da1b1c` from `0x19db790`, its user service is
initialised at `0x3da1b9a`, and the state it reads is **cached from the
XUserAddAsync result** — not from `XUserGetState` or `XUserGetGamertag`, which
the title never calls. Recording it as #1427.

## Counters

| metric | value |
| --- | --- |
| frames per run | 1,051-1,210 in surviving runs |
| `INSERT-FAULT` runs | 6 tonight, at frames 4-108 |
| row fields | `armed=1 done=0 id=0 name=""` |
| facade `impl` | 0 in every unforced run; nonzero only when forced |
