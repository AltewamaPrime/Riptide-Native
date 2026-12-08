command: live runs with in-title hooks on the user-service refresh and insert, plus direct reads of the title's mode and id caches from the account-name poll
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the user record is inserted and signed in; the sign-in predicate still fails because the title's mode global is -1, set from an id comparison that compares a pointer to a generated id
title: The account row is gated by mode = -1, not by a missing user record

```text
insert  0x3db1140(svc, idx, user) writes [svc + idx*8 + 0x2e0]
  record absent  : USER-RECORD n=0..27  record=0x0
  record present : USER-RECORD n=28..299 record=0x10d6945b8 state80=0x35
mode    [0x6C31B50] = 0xFFFFFFFF for the whole run
ids     [0x6C31B30] = [0x6CB4868] = 0xf971f01440bac27b
record  [record+0x88] = 0x10d6946d8   (a heap pointer, not the id)
```

# The account row is gated by mode = -1, not by a missing user record

## Two earlier findings corrected

1. **"The user service holds no player record" is withdrawn.** It came from a
   probe capped at eight samples, all taken before the first refresh. With the
   cap raised, the record is absent for calls 0-27 and present from call 28 to
   the end of the run: `record=0x10d6945b8`, `[record+0x80]=0x35`, so bit 0
   (the service's signed-in answer) is 1 for most of the run.
2. **The mode in the sign-in predicate is not read from `0x98482b8`.** The
   predicate is `0x388490 -> 0x3884a0 -> 0x5229610(mode)`, and the mode comes
   from `[0x6C31B50] & 3` via `0x5268620`. `0x98482b8` is only the base of the
   per-mode word array that `0x5229610` indexes. Earlier readings of
   `signin_word` therefore described a slot the title was not consulting.

## What now blocks the row

The predicate `0x5229610` returns `(word[mode] >> 1) & 1`, but only after
`test al, 0xfc` on the mode dword: any bit above `0x03` makes it return 0
immediately. The measured mode is `0xFFFFFFFF`, so it returns 0 without reading
any word.

The mode is written by `0x3dca480` (`if (g != mode) g = mode`) from `0x22076xx`:

```text
0x22076d2  cmp  dword [rsi+0xa0], 3
0x22076d9  ja   0x22076f7          ; index > 3
0x22076db  call 0x582c8e0          ; accepts the user?
0x22076e3  test al, al
0x22076e5  je   0x22076f7          ; no -> mode = -1
0x22076ef  mov  edi, [rsi+0xa0]    ; mode = the user's index
0x2207701  mov  ecx, edi
0x2207706  call 0x3dca480          ; set_mode
```

`0x582c8e0(user)` is `((!0x1acf3d0(user)) | [user+0xb9]) & 1`, and
`0x1acf3d0(user)` is `(id != -1) && ([user+0x88] == id)`, where `id` is the
cached current-user id. Measured after the record exists:

```text
[user+0x88] = 0x10d6946d8            (a heap pointer)
id          = 0xf971f01440bac27b      ([0x6C31B30] = [0x6CB4868])
```

So the comparison is false, `0x582c8e0` returns 1, and the mode stays `-1`.

The id path: `0x1b132b0` caches at `0x6C31B30`; it calls `0x1a50de0`, which
reads `0x6CB4868` and fills it with `0x5db2610`, which calls `0x216f10`. The
value `0xf971f01440bac27b` is generated once and cached; `0x216f10` contains
clock arithmetic, so it is not obviously an XUID or a local id.

## Confirmed / probable / hypothesis

- **Confirmed** (two signals): the record exists and is signed in for most of
  the run (`record != 0` at 272 of 300 samples; `[record+0x80] & 1 = 1`).
- **Confirmed**: mode is `0xFFFFFFFF` at the start and at the end of the run,
  and the predicate bails on it before consulting any word.
- **Confirmed**: `[user+0x88]` is a heap pointer and differs from the cached id.
- **Probable**: `[user+0x88]` is not the field the comparison intends, or it is
  written by a path that did not run, because a pointer compared against a
  generated 64-bit id can never agree.
- **Hypothesis**: the generated id (`0x216f10`) is a session/user id the title
  would normally take from the platform user, and `[user+0x88]` would hold that
  same value had the user been constructed from a normal platform identity.

## Disproven, with what replaced it

- "The service list is empty" -> present from call 28 onward.
- "The sign-in bit at `0x98483fc` bit 1 is the gate" -> the gate is the mode
  dword at `0x6C31B50`, which is `-1`; the word array is only read after it.
- "The change event is the bridge" -> the reference's registration is a stub
  that never fires, and our queued delivery changed nothing.
- "Handle churn blocks the insert" -> `RIPTIDE_USER_STABLE=1` changed nothing;
  the insert succeeds with distinct handles.

## The change callback's real calling convention

The callback the title registers (`0x2211c80`) does not take
`(user, event, context)`. Its own code settles the order:

```text
0x2211c8c  mov rdi, rcx         ; arg1 -> `this` for the dispatcher
0x2211c8f  mov esi, r8d         ; arg3 = event, forwarded
0x2211c95  call 0x2212160       ; build the user descriptor
0x2211ca0  mov r8d, esi
0x2211ca6  call 0x2212190       ; (this, descriptor, event, 1)
```

`0x2212190` locks `[this + 0x5d0]` and switches on `r8d`: 0, 2 and 5 have
handlers, anything else is dropped. So the platform contract is
`callback(context, user, event)` with the event in `r8d`; `edx` is ignored.

This explains both earlier failures without any timing story:

- `(user, 0, context)` put the context pointer into `r8d`, so no event case
  matched and the delivery was a silent no-op;
- the frame-tick variant additionally made `rcx` a small user allocation, and
  the handler's `[rcx + 0x5d0]` lock read outside it - the frame ~20 fault.

With the corrected order the callback runs and returns without a fault:

```text
XUSER change event delivered context=0x7ff8dd293020 user=0x282555775e0 event=0
D3D12-PRESENT frame=1442 status=0x00000000      (no dump)
```

The publish path still does not run (`publish-user=0`, mode `-1`), so event 0
alone is not sufficient; the branch inside `0x2212200` is being measured next
(`cb-validate` at `0x2212218`, `cb-skip` at `0x2212277`, `cb-update` at
`0x2212930`).

## Next

Establish from static analysis what `[user+0x88]` is and who writes it, and
what `0x216f10` derives the cached id from. Then the smallest change is the one
that makes those two values agree through a platform truth, not by writing the
globals.
