```text
command: target\release\examples\run.exe --exe <title> --cache %TEMP%\opencode\coord-attach-2
date: 2026-12-07
host: Windows, NVIDIA RTX 5070, real D3D12 device
result: the account provider can be created, attached and linked; page readiness is a separate write; the picker build is still not reached
```

# The account page wall, step by step

**Status:** the platform account provider can be made to exist and link to the
facade; the page can be marked ready; the picker build is still not reached and
the slot stays at the sentinel `0x3ddbde0`.

## What the probe shows in a normal run

```
ACCOUNT-PROBE frame=120 impl=0x0 page=0xd0d72bf50 picker=0x7ffe962fbde0 page_state=0 page_flag=1
... identical through frame 840 ...
```

- `impl` is `*(u64*)(base+0xaad5e08+8)`, the facade's platform provider. Zero
  for the whole run.
- `page_state` is `page+0x68` (readiness needs 3) and `page_flag` is `page+0x3c`
  (init writes 1, readiness needs 0).

## Why the provider never attaches

The attach site `0x40eb410` has two callers, both refresh sites (`0x40eb37d`,
`0x40eb518`). The refresh callback `0x40eb210` reaches them only on event `5`
and only when the mode CVar (`0x99aa5d0`) is 3; the default is 1. The account
path is therefore effectively dead by configuration, independent of when our
XUser sign-in completes.

## What works when driven

`RIPTIDE_ACCOUNT_ATTACH=1` seeds the three gate values the attach re-checks
(sign-in state at `0x6c31b50`, ready flag `0x98489c0`, signed-in bit at
`0x98482b8+0x144`), creates the provider with `0x3ec39e0(0)`, attaches with
`0x40eb410(facade)` and pushes with `0x40eb500(facade)`:

```
ACCOUNT-ATTACH frame=120 made=0xd195916c0 attached=0xd195916c0
  facade=0x7ffe9cff5e08 linked=0x7ffe9cff5e08 singleton=0xd195916c0
```

`RIPTIDE_PAGE_READY=1` writes the readiness pair the page predicate reads:

```
PAGE-READY frame=120 page=0xd08c22300 state=3 flag=0 picker=0x7ffe962fbde0
ACCOUNT-PROBE ... page_state=3 page_flag=0
```

## What is still missing

The picker slot stays a sentinel: `0x3ddbde0` is `page+0x78` until the page's
element build runs. `page->vt+0x80` (`0x654cf30`) is a **data table** (the
element class whose slot 0 is `0x5af53b0`), not a callable vfunc; calling it
directly crashed the title at the trigger frame, and it crashed again with the
provider attached and the page marked ready (`AV`, no `PAGE-BUILD` line). No
static site calls the page's `+0x80`, so the frontend element pass is the only
path, and that pass does not run for this page in our build.

## Combined attempt

```
ACCOUNT-ATTACH frame=120 made=0xd19fed0e0 attached=0xd19fed0e0 linked=0x7ffe9cff5e08
PAGE-READY   frame=120 page=0xd0d71dc50 state=3 flag=0 picker=0x7ffe962fbde0
EXCEPTION first code=0xc0000005 rip=0x7ff7b3ff92af info0=0x0 info1=0xffffffffffffffff
```

The AV is at a host address, consistent with entering the element table rather
than a function. Do not retry the direct call.

## The page's element is never instantiated anywhere

A whole-`.text` scan (native lane) settles it:

- `0x654cf30` is the **element object's vtable** (object size 0x98); its getter
  `0x19db790` allocates the single instance and stores it at `0x98c1040`. Slot 0
  `0x5af53b0` takes `rcx` = element, `rdx` = parent, stores the parent at
  `+0x10` and allocates three child nodes. There is **no direct call** and only
  one `call 0x5800410` in the image; the slot is reachable only through the
  element vtable, and no page-bound element is ever constructed.
- Page registration (`0x5a917a0`) inserts the page into the **global lifetime
  list** (`0x1b0bc20`, head `0x9aea338`); it does not register it with the UI.
- The UI pass `0x19db7e0` never reads `0x9aea338`, `0x98f84d8` or `0xaad5e18`.
- The on-screen account row is the static node `0xaad5e70`, owned by
  `0x40ebec0`/`0x40ebf40`, independent of the page.

Consequence: the picker cannot be built in this build by any path we have, and
the `PLAYER` row is not a picker entry. The account screen is the static row
plus the platform's own UI, which Riptide does not emulate.

## The row never reads the pad

Whole-`.text` analysis of the row's vtable settles the input theory:

- `row+0x78` (the `(Y)` label's neighbour) is **not a press latch**: it is the
  current account id. Its only writers are the ctor (0), the reset slot
  `0x27ed3a0` (0) and `0x27ee380`, which reads a pending id and compares it.
- The action handler `row+0xe0` = `0x27ed5f0` consumes a **reflected action id**
  (`+8`), with `TryGet` and a target widget; it switches on ids
  `0x69b5b5b`, `0x4b5e6bca` and `0xbba288ab`. Those ids appear nowhere else in
  the image - they are joaat names resolved from UI content at runtime.
- No `call [reg+0xb0]` exists anywhere in `0x27e9000..0x27f0000`: the row does
  not read GameInput at all. Beyond `GetCurrentReading`, the missing piece is
  the pad-bit to action-id translator (an input-state module at `0x5268xxx`,
  unverified), not an HLE return value.
- The user manager at `0x9ab3020` (vptr `0x6187bb0`) has slot 6 at
  `0x27ed6a9` = `xor eax,eax; ret`: a **hardcoded false**, so the
  `0xbba288ab` (commit account) branch always returns before slot 7.
- No OS service is on the press path: the exe imports no XUser/XGameUi, and
  XUser arrives through the xgameruntime pseudo-module.

Consequence: no loader-side input change can make the press land. The account
commit needs a platform-supplied user manager vtable (the provider path), and
the action ids come from UI content we do not instantiate.

Read chain for a future probe: `row+0x48` armed, `+0x49` done, `+0x78` account
id, `+0x80` gate, `+0x81/+0x82` pending pair, `+0x83` checked; globals
`0x78ace50` mode, `0x78ace98` pending id, `0x78acea0` pending flag,
`0x78ace58` name.

## The manager's slot 6 is a shipped false, and patching it would not open the picker
The user manager's slot 6 entry (`[0x6187bb0+0x30]` = `0x6187be0`) holds the
shared "return false" filler RVA `0x4810` (`33 C0 C3`), which appears 100,069
times in the image. Its contract is `bool(this, key, *out, *name)`; on success
`*out` must be a nonzero id matching the row's tracked id and `*name` a string,
after which the commit branch runs slot 7 and the row emits self-event
`0x3ccaf19b`.

It is the **shipped** implementation: one store to `0x9ab3020` exists
(`0x5978881`) and no site replaces the vtable. A surgical patch would have to
replace the single `.rdata` qword (not the shared filler), and its only effect
is completing the row's action - it does not push a page, so it cannot open the
picker. Not pursued.

## A loader thunk in slot 6: called, but only by the tracker

`RIPTIDE_ACCOUNT_COMMIT=1` rewrites the single vtable qword for this manager
(`[base+0x9ab3020]` is the embedded object's vptr; the entry must equal
`base+0x4810` or the patch refuses) to a loader thunk that returns success and
echoes the key. It is safe: 1,363 frames, no fault.

```
ACCOUNT-COMMIT frame=120 vptr=0x7ffe986a7bb0 slot6=0x7ffe92524810 thunk=...
ACCOUNT-COMMIT thunk key=0x0 calls=1   (then calls=2,3,4)
```

Every call passes `key=0`, which is the per-frame account **tracker**
(`0x27ee2a0`), not the row's commit (which would pass the tracked account id
from `row+0x78`). So the query path runs and the commit branch is never
reached: the row's action id never arrives. The screen does not change
(`B506 C82 B60 C156 B60 C156 B60 C59`).

That pins the remaining gap exactly at the pad-bit to action-id translator,
which is title/content side and outside what a loader return value can supply.

## Boot cost, before and after the two caches

Same binary, same pack, same title; the FPS line reports each split.

| measure | no cache | root cache | root + stage cache |
|---|---|---|---|
| frame 60 | 39.3 s | 19.2 s | **16.8 s** |
| root signature per creation | 2.20 ms | 0.20 ms | 0.22 ms |
| pre-root work per creation | 0.50 ms | 0.50 ms | **0.06 ms** |
| host create per creation | 0.03 ms | 0.02 ms | 0.02 ms |
| root signatures reused | 0 | 51,384 | 51,188 |

The title precompiles 56,204 pipelines; 51,384 share one root signature (same
shader reflection) and a few hundred shaders back all of them, so both caches
are pure and default-on (`RIPTIDE_ROOT_CACHE=0` disables the first).

## Corrections

- `0xa6c31b50` is outside the image (`SizeOfImage = 0xb06d000`). The sign-in
  state dword is at RVA `0x6c31b50`.
- The change-event callback still crashes the title after the handle fix
  (`AV at +0x2215c35`, frame 20), so it cannot be the trigger.
