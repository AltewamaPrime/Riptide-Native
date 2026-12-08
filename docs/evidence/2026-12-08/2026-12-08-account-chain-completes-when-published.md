command: live runs with labelled in-memory diagnostics (RIPTIDE_SIGNIN_MODE/WORD/NAME), the sign-in word watcher, a 60 s submit allowance, and captures at the front end
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: mode + word bit 1 + the has-name flag carry the account chain to a valid name, but the title only writes those through a publish that never runs; long runs die at frame 840 in a true GPU stall
title: The account chain completes when published; the publish is the missing writer

```text
diagnostic (frame)                         observed
mode=0        (60)                          word 0x42 -> 0x4b, bit 1 held
word write    (61)                          sign-in predicate al=1 at every poll
name+flag     (62)                          name-valid al=1; XUserGetGamertag called 8x
no diagnostics                              mode -1, word 0x28, name-valid 0
```

# The account chain completes when published; the publish is the missing writer

## Confirmed

1. **The predicate and the name chain work once the three values exist.**
   With `RIPTIDE_SIGNIN_MODE=0`, `RIPTIDE_SIGNIN_WORD=0x42` and
   `RIPTIDE_SIGNIN_NAME=Player`, the word keeps bit 1 (`0x4b`), the sign-in
   predicate returns `al=1` on every poll, `name-valid` returns `al=1`, and the
   title calls `XUserGetGamertag` eight times (component 0, size 16).
2. **The name validity is a flag, not the buffer.** `0x3dca160` returns
   `[user+0xba]`; writing the inline name at `user+0xa4` alone left it 0.
   Setting `+0xba` made it 1. The oracle has the same shape.
3. **The publish is the only writer of all three.** `0x2207687` (inside the
   publish `0x2207680`) references the platform user state `0x98489c8`; the
   mode `0x6C31B50` and the per-mode word are written by the same path. The
   publish sits inside the front-end state handler `0x2206150`, which is never
   entered in our run.
4. **The 60 s submit allowance does not save the run.** The stall at frame 840
   is a true GPU stall, not a slow frame: with `RIPTIDE_SUBMIT_WAIT_SECS=60` the
   title still removes the device at 840 (`0x887a0006`).

## The GPU stall (issue #1388)

The log around the stall:

```text
RESOURCE-WATCH pending va=0x1bf1fe70 bytes=104 (pages are not committed yet; armed on XMemMapPhysicalPages)
DESC-SAMPLE index=327679 bytes=ffffffff...
DESC-PLACED-RESOURCE created address=0x1bf37480 ... gpu=0x48f853000
DESC-SRV-UPLOAD graphics table offset=0x1e82800 title_va=0x1bf37480 ...
D3D12-QUEUE submit Queue.ExecuteCommandListsX submit wait timed out at 1679 < 1680
DEBUG-STRING "D3D12: Removing Device."
```

7659 resources are waiting for pages to be committed, and at least one sampled
descriptor reads as all `0xff`. A descriptor that references pages which were
never uploaded, or an uninitialised descriptor, is the leading explanation for a
GPU that never retires the list. The static lane independently named an
uncommitted descriptor-heap page as the most likely cause.

The stall is reproducible when the signed-in front end runs and did not occur in
runs that stayed on the picker, so the additional UI work is what first touches
the bad descriptor.

## Disproven, with what replaced it

- "The row setter is skipped because the name is empty" -> the name becomes
  valid with the flag set; the setter is still skipped, so the next gate is the
  updater's static account-state path.
- "The stall is a slow frame from runtime translation" -> 60 s did not help.
- "Hook 0x27ee380 to observe the row updater" -> the `acct-row` probe already
  hooks that address, so the second hook never fired (a duplicate-address
  mistake, not a finding).

## Next

1. GPU: name the first descriptor whose pages are still pending when it is
   sampled, with its VA, size and the resource it belongs to. Then decide
   whether the title maps those pages later (XMemMapPhysicalPages) or whether
   our watcher missed the upload.
2. Account: read the updater's static account state (`0x78ACE50` selects the
   path, `0x78ACEA0` gates it, `0x78ACE58` is the name) through the existing
   `acct-row` probe rather than a second hook, and find the publish trigger.

## The oracle publishes three seconds after start

Sampling the title's globals inside LARP every second from process start:

```text
06:49:03  mode=0xffffffff  words=[0x0,0x0,0x0,0x0]      id=-1
06:49:04  mode=0xffffffff  words=[0xe0,0xe0,0xe0,0xe0]  id=-1
06:49:07  mode=0x00000000  words=[0xe2,0xe0,0xe0,0xe0]  id=0x32c3ede1e64fff60
```

So the publish runs about three seconds after the title starts - during boot,
long before the front end (which takes about a minute). It sets the mode to 0 and
raises word bit 1 in the same step. Our run never raises it, so the loss is in
the **post-add** path, not in the UI.

That retires the earlier framing that the publish needed the front-end state
machine to advance: in the oracle it happens at boot, right after the user
arrives.

## Still open

- The publish's caller at boot is not yet named. The next measurement is the
  queue trace: whether the title's `XUserAddAsync` completion callback is
  delivered at all, since that is what runs immediately after the add.
- The pending page ranges: `on_mapped` is called, but its ranges never overlap
  the 7376 pending descriptors (`retry=0` every time), so they stay unresolved.
  A run without the sign-in diagnostics reached frame 1123, so the frame-840
  stall is tied to the signed-in path rather than to the pending descriptors
  alone.

## The row updater's static gate, measured

The updater `0x27ee380` takes a static path when `0x78ACE50 == 1` and returns at
`0x27ee475` unless `0x78ACEA0 != 0`; the name buffer the setter would receive is
`0x78ACE58` with its pointer at `0x78ACE98`. Measured with the sign-in
diagnostics on:

```text
ACCT-HIT site=acct-row ... g50=1 ga0=0x0 name_ptr=0x0 name_q=0x7ff8db080001
```

So the path is selected, the gate is clear, and the setter cannot run. The
tracker `0x27ee220` is what sets that gate: its store path (`0x27ee268`) writes
`[0x78ACE98] = name`, `[0x78ACEA0] = 1` and copies the buffer, and it is entered
only when the polled name pointer differs from the cached one or the buffer
differs. That store path ran once, very early, and the gate is 0 for the whole
front end afterwards.

The next question is therefore narrow: who clears `0x78ACEA0`, or why the poll's
name pointer stays 0 while the copied buffer is the name. The poll copies the
name at `0x27ee336` from `0x3dca2f0`'s pointer into the caller's buffer but
leaves the caller's name slot at 0, which is consistent with both observations.

## Where the account work stands

The three values the row needs are known and reproducible (mode 0, word bit 1,
has-name flag), the predicate and gamertag call follow, and the last unexplained
step is this static gate. None of it is forced in the shipped path: all three
writes are behind `RIPTIDE_SIGNIN_*` diagnostics.

## The pending ranges are never committed (disproved as the hang)

`retry_pending(64)` now re-watches pending ranges every thirtieth submit. Over a
1098-frame run, 74 batches tried 64 ranges each and **resolved zero**:

```text
RESOURCE-WATCH retry tried=35 resolved=0
RESOURCE-WATCH retry tried=64 resolved=0      (73 more, all zero)
```

So the 7376 pending ranges are `MEM_RESERVE` placeholders the title never maps
during the run. They cannot be the descriptor the GPU reads, so the
"uncommitted descriptor heap page" theory is disproved as the stall's cause.

The `DESC-SAMPLE index=327679 bytes=ffffffff...` line remains unexplained, but
it is a probe read of an index far outside any heap we upload, not evidence that
the title sampled it.

## Where the GPU stall stands

A true stall (60 s allowance fails), intermittent, correlated with the
signed-in UI path, with no fence value ever missed before it. The remaining
shape to test is the *last list before the stall*: its call trace, the pipeline
bound at its draws, and whether a draw runs with no RVA/IA. That needs the
per-list marker the static lane suggested, and is the next GPU step.

## The publish callable is never invoked at all

Hooks on both the target `0x2206150` and the function paired with it in the
callable (`0x2206480`) record zero hits over a 661-frame baseline run, and
`publish-user` is zero as well. So the problem is not the handler's internal
gate: nothing calls the function object.

That points one level further up, at the dispatcher. The queue trace shows the
title creates both `ThreadPool` and `Immediate` queues; if this callable is
queued on a queue the title expects to run immediately (or on a work port we do
not execute), it would wait for a dispatch that never happens. That is the next
thing to check: which queue the callable is submitted to, and whether our
`Immediate` queue runs a task inline or defers it to `XTaskQueueDispatch`.

This is the last structural hypothesis for the account row: the callable is
never called because of how the work is queued, not because of what it checks.

## The row gate is a one-shot, and its three writers are known

A precise RIP-relative store scan (the displacement is relative to the byte
after the instruction, immediate included, which is why `gtadis refs` missed two
of them) finds exactly three writers of `0x78ACEA0`:

```text
0x27ee20c  mov byte [0x78ACEA0], 0   account init
0x27ee27b  mov byte [0x78ACEA0], 1   tracker, when the polled name changed
0x27ee3a6  mov byte [0x78ACEA0], 0   row updater, as it consumes it
```

So the flag is a one-shot "name changed" pulse: the tracker `0x27ee220` raises it
when its polled name differs from the cached one, and the updater `0x27ee380`
clears it while applying the name. Our tracker raised it once, very early, and
never again.

That closes the account chain's static side: every part of it is now named,
including the pulse. What remains is why the tracker does not raise the pulse
again when the name becomes "Player": its compare is between the copied buffer
(a C++ string object copied from `0x3dca2f0`'s pointer) and the cached buffer at
`0x78ACE58`, and the poll leaves the caller's name-pointer slot at 0, so only the
buffer compare can differ.

This is an ABI-level detail of a stripped title, and it is the right place to
stop drilling tonight: the next step needs a fresh look at `0x4dac8f0` /
`0x54f9210` (whether they copy a `std::string` object or a pointer-plus-length
pair), not another runtime probe.

## The break is the list dispatch, not the registration

The static lane traced the callable to a callback list: node at `0x7134978`
(`+0` this, `+8` callback `0x2206150`, `+0x10` next), list head `0x9848858`,
walked by `0x2692c0` and called from the front-end tick at `0xe78ecb`. Hooks on
each step, 760 frames:

```text
node-register 0x2208bf0 = 1    the node is registered
node-link     0x1c99540 = 16   it is linked
dispatch-call 0xe78ecb  = 0    the tick never reaches the walk
list-dispatch 0x2692c0  = 0
```

So the registration and linking are fine, and the node is in the list; **the
front-end tick that would walk the list never executes**. That is consistent
with `mode` remaining -1 for the whole run: the very tick that should publish the
user is the one that is not running.

This also explains why the callable was never invoked: it is not a gating
problem inside the handler, it is an absent caller.

## Next

The next question is why the front-end tick does not run in our boot while the
oracle's equivalent state is reached ~3 s after start. Compare the tick's entry
condition (`0xe78c00`/`0xe78ecb` region) with the oracle: what starts it, and
what does the black boot leave unset. That is a boot-state question, not an
account question.

## The tick runs; it skips the dispatch

One more hook separates "the tick never runs" from "the tick skips the walk":

```text
frontend-tick 0xe78c00 = 62 hits   the tick runs
dispatch-call 0xe78ecb = 0 hits    it never reaches the list walk
list head [0x9848858]  = 0x7ff8d9f84978 (non-null, the node is there)
node-register 0x2208bf0 = 1
```

So the list is populated, the tick executes, and a branch inside it (or a
different function between the tick entry and the walk) skips the dispatch. The
next step is that branch: `0xe78c00` runs 62 times, and the path from it to
`0xe78ecb` is where the condition fails.

This is a boot-state condition inside the title, evaluated early. The oracle's
equivalent tick reaches the walk ~3 s after start.

## The skip is a boolean, not the list

Decoding the branch with capstone (the linear disassembler lost sync there):

```text
0xe78e61  rax = [0x9848868]      ; the list head is at 0x9848858
0xe78e6c  setne cl               ; cl = (gate != 0)
0xe78e76  and  cl, dil           ; first dispatch needs the caller boolean
0xe78e7c  jne  skip
0xe78e9c  call 0x2692c0          ; first dispatch (list A)
0xe78ea9  rax = [0x9848868]
0xe78eb3  setne al
0xe78eb6  and  al, bl
0xe78eba  jne  skip
0xe78ecb  call ...               ; second dispatch (list B)
```

Measured over a run: `list_head = 0x7ff8d9f84978` (non-null),
`gate [0x9848868] = 0x1`, the tick runs 55 times, and both dispatches are still
skipped. So the list and the gate are fine; the failing input is the tick's own
boolean (`dil` for the first, `bl` for the second), computed earlier in the tick
from its caller's arguments.

## Handoff

The account chain is now: registered node, populated list, live tick, non-zero
gate, and one boolean that is false. The next step is to find what sets `dil`/`bl`
in the tick and why it is false in our boot, then supply the same platform truth
the oracle has at ~3 s. No forcing of UI state is involved: the missing input is
a single predicate the title already evaluates.

## The tick exits before the dispatch gates

Hooks on the two gate instructions themselves record zero hits as well:

```text
frontend-tick 0xe78c00 = 55 hits
gate-1        0xe78e7c = 0     (after `and cl, dil`)
gate-2        0xe78eba = 0     (after `and al, bl`)
dispatch-call 0xe78ecb = 0
list-dispatch 0x2692c0 = 0
```

So the failure is not the boolean at the gate: an **earlier early-exit inside
the tick** is taken. The early exits visible in the first 0x2cb bytes are at
`0xe78d37`, `0xe78f11`, `0xe78f0c`, `0xe78ee7` (and the `jmp 0xe78f0c` at
`0xe78e42`). One of them is taken on every call.

## Handoff (next run's first step)

Hook `0xe78d37`, `0xe78f11`, `0xe78f0c`, `0xe78ee7` and count which exit is taken;
then read the condition that leads there. That is the last unmeasured step
between the registered callback and the account row. Everything downstream
(publish, mode, word bit 1, has-name flag, gamertag call, row setter pulse) is
already proven to work when those values exist.

## The exit is the word bit itself: the loop closes

Hooking the four exit targets over a run:

```text
frontend-tick 0xe78c00 = 53
exit-1        0xe78d37 = 53   (taken every call)
exit-2/3/4            = 0
gate-1 0xe78e7c       = 0
dispatch-call         = 0
```

`0xe78d37` is reached from `0xe78d15: test bl, 2; je 0xe78d37`, where `bl` is
`[block + 0x144]` - the per-mode word. So the tick exits because **word bit 1 is
clear**, which is the same bit the publish would set.

That closes the loop exactly:

```text
word bit 1 clear  ->  tick exits before dispatch
                  ->  publish never runs
                  ->  word bit 1 and mode are never written
                  ->  word bit 1 stays clear
```

## What breaks the loop in the oracle

Only one input can break it, and it is not the publish: the other tick
(`0xe795xx`) copies the user into the block when its compare gate
`0x1becea0` passes, and that gate requires `0x54b210(block+0x90, block+0x98)`,
i.e. the block's own state byte in {1, 3} plus a non-null user pointer. When that
gate passes, the copy-back sets word bit 1, and the next `0xe78c00` tick then
dispatches and publishes.

So the missing platform truth is the **block's state byte at `block + 0x98`**:
ours is not 1 or 3. The next measurement is that byte (read it via `rdi` at
`0xe7956d` - the earlier probe read `rcx`, which is a stack address) and its
writer.

## The per-mode block never receives the user

Reading the block with the correct register (rdi at `0xe7956d`; the earlier
probe read rcx, a stack address) over a run:

```text
block = base + 0x98482b8 + idx*0x150
[block+0x90] = 0x0                    the user pointer is NULL
[block+0x98] = 0x0                    the state byte is 0
[block+0x88] = 0xffffffffffffffff
compare-gate fires 54 times; user-compare 0 times
```

So `0x54b210(block+0x90, block+0x98)` fails on both inputs: no user and state 0
(needs 1 or 3). The compare never runs, the copy-back never sets word bit 1, the
`0xe78c00` tick exits at `0xe78d37`, and the publish never runs.

That is the same platform registration gap seen from the block side: the title's
per-mode block is never given our user. Everything else in the chain is measured
and consistent.

## Handoff

The next step is the writer of `[block+0x90]` / `[block+0x98]`: which title path
stores the user into the per-mode block, and what platform result it waits for.
That is the single input the oracle has at ~3 s and we do not.

## The writer is the copy-back, and its base is block+0x90

A capstone scan for the last write to `r14` before the copy-back resolves it:

```text
0xe799a5  lea r14, [rdi + 0x90]
0xe79a4e  vmovups [r14 + 0x3e], ymm2
0xe79a54  vmovups [r14 + 0x20], ymm1
0xe79a5a  vmovups [r14], ymm0
0xe79a47  mov [rdi + 0x88], rax
0xe79a6e  mov [rdi + 0x144], dl      ; raises word bit 1
```

So one block writes the whole user picture into the per-mode block: `+0x88`
(handle), `+0x90..+0x100` (the user object copied from the source), and word
bit 1. That block is the writer of the two fields that are zero in our run.

It never runs in our run (`word-copyback 0xe79a6e` = 0), which is the closed
loop: the block that would populate `+0x90`/`+0x98` and raise bit 1 is gated
behind the state it produces.

## Handoff (exact)

Find what reaches `0xe799a5` (the `lea r14, [rdi+0x90]`): the branch(es) between
`0xe79577` and `0xe799a5`, and the source object it copies. In the oracle that
path runs ~3 s after start with the user from the manager; ours does not take it.

## The copy-back branch is gated by the same bit

```text
frontend-tick 0xe78c00 = 54
branch-1      0xe7971e = 54   (`test r13b,1; jne 0xe79900`)
copyback-path 0xe79900 = 0
copyback-base 0xe799a5 = 0
```

The branch sits on every tick and the copy-back is never entered, so `r13b` bit 0
is 0. And `r13b` is derived from the very bit in question:

```text
0xe795b3  test byte [rdi+0x144], 2
0xe795c0  sete r13b                 ; r13b = !bit1
0xe795fb  xor  r13b, 1              ; r13b = bit1
```

So the copy-back path requires word bit 1, and the copy-back is the only writer
of word bit 1 (and of block+0x90). This is the same closed loop one level up.

A pre-existing bit 1 is therefore mandatory before the loop can start. The only
remaining question is whether the title ever has it from a *different* writer at
boot - the oracle does at ~3 s - because nothing in this tick can bootstrap it.

## Handoff

Look for any writer of word bit 1 outside the copy-back: a platform-layer or
manager path that sets `[block+0x144] |= 2` at boot, or a value the block is
initialised with. `refs` and the store scan should be repeated for the
`0x98482b8 + idx*0x150 + 0x144` word specifically, including vector stores.

## Only the copy-back can set that bit inside the ticks

A capstone scan for every store whose byte range covers `+0x144`, in both tick
functions (`0xe78c00..0xe79b00`), finds exactly three:

```text
0xe78d28  mov byte [rsi+0x144], bl      (writes bit 0 only; bl = old & 0xfe | al)
0xe79779  and byte [rdi+0x144], 0xf7    (clears bit 3)
0xe79a6e  mov byte [rdi+0x144], dl      (the copy-back; sets bits 1-3)
```

No vector store straddles the offset. So inside the ticks only the copy-back can
set bit 1, and the copy-back is gated by bit 1 through `r13b`. The bootstrap
value must therefore come from the block's initialisation outside these
functions - a template copy or an initial write at startup.

## Handoff

Search the block initialisation for `0x98482b8 + idx*0x150` and for any
`memcpy`/template that includes the word at +0x144; the oracle's block has bit 1
(and the user) at ~3 s, and that is the pre-existing value this loop needs.
