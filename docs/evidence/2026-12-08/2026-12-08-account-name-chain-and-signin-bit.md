command: live runs with branch-level hooks inside the account-name poll, a direct read of the title's sign-in state, and the account/row hook counts from one run where both sides ran
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the account name chain fails at the sign-in predicate because the title's own sign-in bit is clear; the player record and manager are both present
title: The account name chain fails at one clear sign-in bit

```text
0x388490  sign-in predicate          al = 0        (8/8 calls)
direct    gate [0x98489c0] = 1, mode 0, word [0x98483fc] = 0x40000000a8, bit1 = 0
0x27ee303 fallback string service    al = 0        (8/8 calls)
0x2391b70 name setter                0 calls       (acct-row ran 16 times that run)
manager   [0x9ab3020] -> 0x7ff8ce527bb0, vtable 0x7ff8ca5b0fe0, holds handle + XUID + 1 device
```

# The account name chain fails at one clear sign-in bit

## Confirmed (two independent signals each)

1. **The title believes nobody is signed in.** Two signals:
   - the predicate `0x388490` returns `al = 0` on every one of eight
     observations, taken at the `test al,al` right after the call;
   - the state it reads is directly visible: gate byte `[0x98489c0] = 1`,
     `mode = 0`, word `[0x98483fc] = 0x40000000a8`, so bit `0x02` is clear.
2. **The fallback that would supply the default name also fails.** The service
   call at `0x27ee300` returns `al = 0` on every observation. The manager it
   calls exists and is valid (`[0x9ab3020]` -> object with vtable
   `0x7ff8ca5b0fe0`), so the call is made against a live object.
3. **Consequently the name setter never runs.** In the same run the row update
   `0x27ee380` ran 16 times (tracker 60), and the setter `0x2391b70` was never
   called: the poll's result equals the cached name at `[row+0x78]`, so
   `0x27ee3e3` jumps over the setter.
4. **The player record is not empty.** `[0x9ab3020] + 0x2a8` holds a handle,
   XUID `0x9000000000001` and one device. "The row is missing because the record
   is empty" is disproven.
5. **The change event cannot be delivered as we tried it.** Event 0 at frame
   ~20: access violation reading a heap address inside the title. Event 0 at
   frame 300: access violation writing to 0 at `+0x2215c35`, the title's assert
   path, on the delivery frame. Two timings, two crashes.

## Disproven, with what replaced it

- "The row setters never run" (first measurement): void - that run reached frame
  113 with zero account hits, so no account code ran. Replaced by the paired
  measurement above (16 row updates, 0 setter calls).
- "The local-player record is empty": disproven; the record is populated.
- "The account init is a retry loop": the 12 lines were a probe cap. With a
  growth curve the tracker runs 60+ times and the row 16+ times per run.
- "The black phase is the movie": the movie step, its decode call and its
  writeback probe never fired in an 1138-frame run.

## Probable

- The sign-in bit is set only by the title's change-callback handling, which is
  why both the predicate and the fallback fail. The title's own add-result
  completion is not enough. (The writer is being derived statically; the bit is
  read at `0x3df1af` but written through the array base `0x98482b8`.)

## Hypothesis (not established)

- That a correct change-event invocation would set the bit and make the
  `PLAYER` row appear. This is the next thing to test, and it requires the exact
  callback contract rather than another timing guess.
- That the black phase is an unrendered movie written into a separate plane,
  with `last_ui=0x0` the visible symptom. The movie hooks did not fire in this
  configuration, so the plane path is unproven.

## Where the chain actually stops: an empty user-service list

The deciding function is `0x1b13460` - the user service's slot `0x28`. It looks
up a player record by index with `0x1761e0` and answers **bit 0 of
`[record+0x80]`**. The lookup was probed at the `test rax,rax` right after it:

```text
USER-RECORD n=0..7  record=0x0   (every call)
```

So the service holds **no player record at all**, which is why the record fill
`0x583e800` never runs and the sign-in bit stays clear. The service object
itself is live (`[0x502b2e0]` -> `0xd0d6cc980`, vtable `...d2d200`).

The title never enumerates users by local id: `XUserFindUserByLocalId` is called
**zero** times in a 1131-frame run. So the service list is not filled from that
API, and the platform player manager at `[0x9ab3020]` (which does hold the
handle, the XUID and one device) is not the service's list.

The open question is therefore narrow and named: **what inserts a record into
the user service's list**, and what calls the applicator `0x1b13380`. That is
with the static lane; no UI-list work is useful until a record exists, because
with no record the name is null and the row cannot be attached regardless of
which list is examined.

## Two more causes measured and rejected

**The change event is not the bridge (confirmed).** The reference implementation
(LARP, same title binary) registers the change event through a stub that stores
a token and never calls back, and its account row still appears with the
`PLAYER` entry. So no change callback is needed for the title to learn about the
user. Our own delivered event confirms the thread model but changes nothing:

```text
XUSER change event queued hr=0x00000000 queue=0x1c578872ab0
XUSER change event delivered user=0x1c9b8abc170 event=0        (no crash)
USER-RECORD record=0x0                                          (after delivery)
```

Delivering from a frame tick crashed at both frame ~20 and frame 300; delivering
through the registered queue's completion port does not. That settles the
thread requirement, and nothing else: the record is still absent.

**Handle churn is not the cause (confirmed).** One add and one duplicate mint
different handle pointers in our provider, while the reference returns one
static user for every add and duplicate. `RIPTIDE_USER_STABLE=1` makes ours a
single handle that survives close; the record is still `0x0` and the sign-in bit
is still clear (`signin_word=0x4000000008`, bit 1 clear, gate 1, mode 0).

## Where the insert lives

The record list is filled by `0x3db1140(service, index, user)`, called from the
service refresh `0x3db7d0` only when `0x3db1030` says a refresh is needed, and
only when `[svc + index*8 + 0x2e0] == 0`. The refresh reads its **own** user
manager `[0xA48B020]` (count at `+0x40`, users by the `+0x20` vtable slot), which
is a different object from the platform player manager `[0x9ab3020]` that holds
our handle. The key stored in the record is the handle pointer (`[record+0x70]`),
so distinct pointers for one logical user would churn the record rather than
leave it empty — consistent with the stable-handle run showing no change.

## Corrections (2026-12-08, later runs)

Two statements in this document are superseded; see
`2026-12-08-account-signin-mode-minus-one.md`.

- "The user service holds no player record": the probe was capped at eight
  samples taken before the first refresh. With the cap raised the record is
  inserted at call 28 and stays present.
- "The sign-in bit is bit 1 of `[0x98483fc]`": the predicate's mode comes from
  `[0x6C31B50] & 3`, and the measured mode is `-1`, which makes the predicate
  return 0 before it reads any word. The `0x98482b8` word array is indexed by
  that mode and is not itself the gate.

## What this changes in the plan

The primary objective stays the row, but the target is now precise: make the
title's sign-in state true. That is one bit with a known address, a known
predicate and a known fallback, not a search through UI lists. The UI-list
investigation is deferred until the name exists, because with a null name the
row cannot be attached regardless of which list is checked.
