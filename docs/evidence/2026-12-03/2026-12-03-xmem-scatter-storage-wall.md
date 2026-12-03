# XMem scatter: the storage wall was a placeholder/commit bug

**Runs:** probe 73/74 (instrumentation), 76 (split), 77 (commit), 2026-12-03.

## The `+0xf2cc4b` call is not a path resolver

The call at `+0xf2cc3e` is a thunk whose name is `XMemMapPhysicalPagesScatter`
(the `.rdata` name string at `0x67966e4`; `hle/xmem.rs` exports it). The
`data0.rpf` / `D:\LocalDumps` lines are the **breakpoint reporter's path-key
dump**, not the call's arguments. The storage hypothesis was wrong; the title
was mapping physical pages.

## Root cause 1: mapping a subrange of a larger placeholder

The scatter call:

```text
addresses = 0x500000000, 0x500010000, ...
pages     = 0x137f00, 0x137f10, ...
n         = 6720
```

`0x500000000` is inside the 24 GiB placeholder (`0x100000000..0x700000000`).
`MapViewOfFile3(..., MEM_REPLACE_PLACEHOLDER)` requires the range to be a
placeholder of its own, so it failed:

```text
XMEM-MAP view failed at=0x500000000 frame=0x0 run=1 view=0x0
  state=state=0x2000 protect=0x0 type=0x20000
  error=Os { code: 487, ... "Attempt to access invalid address." }
```

The reference (`victory-hle/src/modules/xmem.rs:1941-2010`, `show_as`/`split`)
cuts the subrange out of the larger placeholder with
`VirtualFree(base, len, MEM_RELEASE | MEM_PRESERVE_PLACEHOLDER)` and retries
the view. `hle/xmem.rs::map_pages` now does the same.

## Root cause 2: the mapped section pages were reserved, not committed

After the split, the view mapped, but the section is created with `SEC_RESERVE`
in `XMemAllocatePhysicalPages`; a mapped view is still reserved. The title's
DirectStorage worker wrote the destination and faulted:

```text
EXCEPTION first code=0xc0000005 rip=... info1=0x500000040
```

The reference commits the mapped range (`Section::commit_shown` →
`commit` → `VirtualAlloc(base, len, MEM_COMMIT, PAGE_READWRITE)`,
`xmem.rs:465-490`, `:2026-2036`). `map_pages` now commits `run * PAGE` after
the view maps.

## Regression test

`a_mapped_physical_page_is_writeable` in `hle/xmem.rs` allocates one physical
page, reserves a 64 KiB placeholder, maps the page, writes a byte and reads it
back, then releases the placeholder. It would fault on the reserved-only page;
it passes after the commit. The integration run is the red-green evidence:
run 76 faulted at `0x500000040`; run 77 does not.

## Run 77 verification

```text
pso=53  removed=0  break_f2=0  av500=0
FENCE-ORACLE stage=CBV completed=0x1 removed=false
```

- `+0xf2cc4b` is gone.
- The `0x500000040` storage write AV is gone.
- Fence still `0x1`; PSOs 53; no `DEVICE-REMOVED`.
- The DStorage calls now proceed: `Queue.EnqueueRequest`,
  `Queue.EnqueueStatus`, `Queue.Submit`, `StatusArray.IsComplete`.

The storage surface is not synthetic: a status entry is published by the
worker after the queued read; the initial `S_OK` entries match the reference
(`dstorage.rs:162-181`). The status command is the ordering point.

## Next first failure

Run 77 reaches a new title breakpoint:

```text
BREAKPOINT rip=... game_scarlett_master.exe+0xabfe1b
BREAKPOINT rsi=0x5eaa2fec50 owner=private/heap
```

This is a title **heap/allocator** breakpoint (the faulting address is a private
heap block), after several more on-demand placed resources. It is not the XMem
scatter and not the storage path. The next slice is the title heap/allocator
state at `+0xabfe1b`, with the same rule: find the creator of the bad block
before changing allocator behaviour.

## Queued: #344 `pitch_texels`

`#344` needs the title's call-site answer for `pitch_texels`; the reference
multiplies the same way, so it may be a misnamed unit, not a bug. Do not let a
contributor change `xg.rs` until the title's use of the value is checked. This
is queued after the current wall, not part of this slice.

No dump retained (launcher removed 22,234,697 bytes; cache `temp` empty), no
upload.
