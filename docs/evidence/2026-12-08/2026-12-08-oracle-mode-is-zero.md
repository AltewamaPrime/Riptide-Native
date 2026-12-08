command: live runs of the same title build under both loaders, plus an external memory reader (read-mode.ps1) sampling the title's globals inside the LARP process
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the working loader has mode = 0; ours has mode = 0xFFFFFFFF. Everything else in the manager record has the same shape on both sides.
title: The oracle sets mode to 0; ours never does

```text
                  ours                     LARP (same title build)
mode [0x6C31B50]  0xFFFFFFFF               0x00000000
id   [0x6CB4868]  0xba3a7341a33244c4       0x4b9b4fceccae38f4     (both non -1)
mgr  [0x9AB3020]  0x7ff8d96a7bb0           0x7ff8da717bb0
slot0 [mgr+0x2a8] 0x7ff8d9968990 (vtable)   0x7ff8d67a9820 (vtable)
u88  [mgr+0x330]  0x7ff8d59fa2f0           0x7ff8d67aa2f0         (pointer, same shape)
ua0  [mgr+0x348]  0xd59f9710               0xd67a9710             (pointer fragment)
ub9  [mgr+0x361]  0xf9                     0xf9
```

# The oracle sets mode to 0; ours never does

## How it was measured

`read-mode.ps1` finds the title image inside the running process (a loader-mapped
image has no module entry, so it scans committed regions for a PE image whose
`SizeOfImage` is the title's `0xB06D000`) and reads the globals directly. In LARP
the image was found at `0x7ff8d4590000`; in ours the values were read by the
in-process probe, and the two agree on every field except `mode`.

## Confirmed

1. **The oracle's mode is 0 and ours is -1.** The mode is the only value that
   differs, and it is exactly the gate the sign-in predicate reads
   (`0x5229610` returns 0 whenever the low byte of the mode has bits above
   `0x03`).
2. **The manager record is not the discriminator.** `[mgr+0x2a8]`, `+0x88`,
   `+0xa0` and `+0xb9` have the same shape in both runs (a vtable, a pointer into
   the image, a pointer fragment, `0xf9`). The earlier idea that `+0x88` must
   hold the cached id is disproven by the oracle's own values.
3. **The cached id is not the discriminator either.** Both sides compute a
   non-`-1` QPC-derived value on first use.

## What this rules out

- "Our user record is malformed": the oracle's record has the same fields.
- "The id comparison at `0x1acf3d0` fails": it cannot be evaluated at all in
  ours, because the mode publish that would call it never runs.

## What it points to

In the oracle the publish `0x2207680` ran at least once and wrote mode 0 (the
user's index). In ours that publish never runs, so the whole sign-in chain stays
at its initialised `-1`. The publish sits inside the front-end state handler
`0x2206150`, which is a registered table entry, and our hook on its entry never
fires.

The next measurement is the one running now: `RIPTIDE_USER_STABLE=1` gives one
handle per user, as the oracle does (its duplicate returns the same pointer and
its close is a no-op), and the screen is captured at frame ~700 to see whether
the platform UI lists the user. If it does, the handle identity is the input the
state machine needs; if it does not, the missing input is elsewhere and the
state handler's own gate (`[this]->vtbl[1]() == 2`, `[r14+0x105] == 1`,
`[r14+0x100] <= 3`) is the next thing to measure.

## Correction to the static lane's report

The lane's item 5 (the record's `+0x88` must hold the 64-bit token) is
contradicted by the oracle, where `+0x88` is a pointer and mode is still 0. The
field that matters is the mode global, not the record's `+0x88`.

## Two inputs that do not move the mode

- **Handle identity.** `RIPTIDE_USER_STABLE=1` gives one handle per user and a
  close that retires nothing, as the oracle does. Mode stayed `0xFFFFFFFF`, and
  the captured front end still showed only `ACCOUNT PICKER`.
- **The speech provider.** `RIPTIDE_SPEECH=1` makes the speech interface succeed
  (slots 8 and 9 called; the speech `MISSING-QAPI` refusal disappears). Mode
  stayed `0xFFFFFFFF`, the capture at frame ~700 was fully black, and the row did
  not appear. So neither handle identity nor the speech interface is the input
  the front-end state machine waits for in this path.

Neither test is wasted: both close off plausible causes, and the remaining
difference is still exactly one value.

## Next

A labelled diagnostic (`RIPTIDE_SIGNIN_MODE=0`, one write at frame 60) tests
whether the mode alone unlocks the row. It is not a fix: if the row appears, the
work is finding the input that makes the title publish 0 itself; if it does not,
the mode is a symptom and the state handler's gate is the target.

## The per-mode word's bit 1, exactly

`RIPTIDE_WORD_WATCH=1` prints the word the predicate indexes whenever it or the
mode changes. With the mode diagnostic writing 0 at frame 60:

```text
frame=1    mode=0xffffffff gate=0  word=0x0    bit1=false
frame=2    mode=0xffffffff gate=0x1 word=0xe0  bit1=false
frame=61   mode=0x0       gate=0x1 word=0xe0  bit1=false
frame=107  mode=0x0       gate=0x1 word=0xe8  bit1=false
```

The word gains bit 3 when the service record lands (frame ~107, before the front
end at ~714) and never gains bit 1.

The tick `0xe795xx` computes the byte it stores there. Its bit 1 is
`gate & !compare`:

```text
0xe795c4  call 0x1b13400              ; the record gate -> esi
0xe795e0  mov  [rsp+0x3e], sil        ; keep it
0xe7958b  call 0x420350               ; the title's current platform user
0xe795a3  call 0x7cc8e0               ; compare it with the service user -> ebx
0xe796f6  mov  cl, [rsp+0x3e]         ; cl = gate
0xe79700  xor  al, 1                  ; al = (compare == 0)
0xe79702  and  cl, al                 ; bit1 = gate & !compare
0xe7970a  add  al, al                 ; becomes bit 1 of the word
```

So bit 1 requires the record gate to pass **and** the title's current platform
user to compare equal to the service record's user. Our gate passes (`0x1`) and
the record exists, so the failing half is the comparison at `0x7cc8e0`, which is
now instrumented (`user-compare`, `compare-result`) to name the two objects and
the reason they differ.

This also explains why writing the mode alone did not move the row: mode was
necessary but the word's bit 1 was never set, so the predicate still returned 0.

## The oracle's word, measured

The reader was extended to print all four per-mode words. With LARP at its front
end:

```text
ours (mode 0):  words=[0x00000028, ...]   bit1 = 0
LARP (mode 0):  words=[0x00000042, 0x00000040, 0x00000040, 0x00000040]
```

So bit 1 is set in the oracle and clear in ours, and mode alone was not the whole
story: the word must also carry the bit the predicate reads. The oracle's mode-0
word differs in four bits (1, 3, 5, 6), so the word is not a simple copy of the
mode.

That is now the single target for the account row: make the title's own tick
produce `0x42` (at least bit 1) instead of `0x28`, then the name chain proceeds
and the row can show the gamertag.

## What the word bit actually unlocks (confirmed on screen and in the log)

With the labelled diagnostics writing `mode=0` at frame 60 and the oracle's word
`0x42` at frame 61, three things happen that never happened before:

1. The word survives and grows to `0x4b` at frame 103. Its bit 1 stays set.
2. The sign-in predicate returns `al = 1` on every poll
   (`NAME name-signin ... al=1 ... signin_word=...4b bit2=2`).
3. The title calls `XUserGetGamertag`: eight calls, component 0, size 16,
   valid handles, all served by our provider.

That last point corrects an earlier statement in these notes: "the title never
calls GetGamertag" was true only while the sign-in predicate was false. It asks
as soon as it believes the user is signed in.

## The next blocker is precise

The signed-in branch is `0x27ee2a0`: predicate, then `0x388470` (the platform
user state, a fixed object at `0x98489c8`), then `0x3dca160` (has a name?),
then `0x3dca2f0` (the name pointer), else the fallback `0x388430`.
`0x388460` shows the name is an inline buffer at `user + 0xa4`, i.e.
`0x9848a6c`.

Measured at the poll: `name-valid al=0`, so the name buffer is empty. The only
reference that writes the platform state object is the publish `0x2207680`
(`0x2207687`), which also writes the mode. So the missing publish explains both
the mode and the empty name: it is one writer, not two bugs.

That is why the row still reads `ACCOUNT PICKER` even with sign-in true, and it
names the remaining work exactly: the publish has to run, or the state object has
to be populated by the title's own path, not by a diagnostic.
