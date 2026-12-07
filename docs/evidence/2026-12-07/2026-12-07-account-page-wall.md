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

## Corrections

- `0xa6c31b50` is outside the image (`SizeOfImage = 0xb06d000`). The sign-in
  state dword is at RVA `0x6c31b50`.
- The change-event callback still crashes the title after the handle fix
  (`AV at +0x2215c35`, frame 20), so it cannot be the trigger.
