# The scatter's page-0 unmap, and what run 112 ends on

**Runs:** 111 (probe, before the fix) and 112 (after), 2026-12-03.
**Pack:** `%TEMP%\opencode\riptide-native-53-release.hsh` (release key
`bacbbd27…`). No game data in the repository. The title wrote a 30,642,893-byte
minidump; `tools/run-bounded.ps1` removed it and nothing was uploaded.

Both runs used `tools/run-bounded.ps1` with
`RIPTIDE_NATIVE_PACK=…\riptide-native-53-release.hsh`,
`RIPTIDE_FENCE_ORACLE=1`, and `RIPTIDE_XMEM_SCATTER_PROBE=1` (logging only).

## `+0xf2cc4b` is `XMemMapPhysicalPagesScatter`, not a path resolver

The earlier "path-key" label was the breakpoint reporter's fixed probes:
`data0.rpf` (`+0x74539f6`) and `D:\LocalDumps` (`+0x678d1bb`) are printed at
every breakpoint and are not the check. The instruction at `+0xf2cc4b` is an
`int3` immediately after the call at `+0xf2cc32`; that call is a thunk to
`xmem.dll!XMemMapPhysicalPagesScatter`, and the code falls into the `int3` only
when it returns 0 (`test eax,eax; jne +0xf2cc4c`). The queue
`CopyPageMappingsBatchX` call is `+0xf2cc7f` (slot 31), *after* the check.

Reference: `public-v082/crates/victory-hle/src/modules/xmem.rs:1317-1354`:
"null `pages`, or a page number 0, unmaps (the title passes 0 for addresses to
clear)". `XMemMapPhysicalPages` with null pages unmaps too
(`xmem.rs:1248-1256, 1286-1288`).

## Run 111: the title unmaps the pages it mapped

```text
XMEM-SCATTER i=0 address=0x540040000 page=0x162590 pages_null=false   # map
XMEM-SCATTER n=3
...
XMEM-SCATTER i=0 address=0x540040000 page=0x0 pages_null=false       # clear
XMEM-SCATTER i=1 address=0x540050000 page=0x0 pages_null=false
XMEM-SCATTER i=2 address=0x540060000 page=0x0 pages_null=false
XMEM-SCATTER n=3
XMEM-SCATTER failed i=0 address=0x540040000 page=0x0
BREAKPOINT rip=0x… game_scarlett_master.exe+0xf2cc4b
```

The same three addresses had just been mapped to
`0x162590/0x1625a0/0x1625b0`; the title then asks for page 0 at each, which the
reference unmaps. Our scatter passed the pointer to page 0 into `map_pages`,
which rejected it as an unknown frame and returned 0.

## Fix

`crates/riptide-loader/src/hle/xmem.rs`:

- `map_pages(address, n, null)` now unmaps the range through `unmap_frames`
  (model `unmap` + `UnmapViewOfFile2(MEM_PRESERVE_PLACEHOLDER)`), as the
  reference does; it returns the address on success, null on a named failure.
- `xmem_map_physical_pages_scatter` maps a null `pages` array or a page value 0
  to the null pointer (unmap), and every other page to its frame.
- Test `a_scatter_with_page_zero_unmaps`: map one page, write/read it, clear it
  with page 0, assert the model is no longer `Mapped`, clear again with a null
  `pages` array, release.

`cargo test -p riptide-loader --lib`: 210 passed. Clippy clean.

## Run 112

```text
scatter_calls=5  scatter_failed=0   +0xf2cc4b = 0
pso=54  translated=1  registered=1  removed=0
native refused (unique)=642  + #53 = 643 reached
#52 162216b9cfd91aaf accepted (calls #46/#52, no failure)
page mapping count=1 pool=0xe1c800000
EXCEPTION first=0  CPP-THROW=0  ENTRY FAULT=0  device removed=0
```

The run goes from 260 reached containers to **643** (642 unique refusals plus
#53), and `+0xf2cc4b` is gone. Only #53 (`40f2f9ed6d702c11`) is translated; the
other 642 are refused by name. The pack still loads (2915 bytes).

## What run 112 ends on: `+0x3dda76b`

The only breakpoint is `game_scarlett_master.exe+0x3dda76b`. There is no AV, no
C++ throw, no entry fault and no device removal; the title writes a
**30,642,893-byte minidump** plus `crashcontext.log`, then tries
`https://submit.backtrace.io/...` (`NET-REFUSE ... ERROR_WINHTTP_NAME_NOT_RESOLVED (12007)`).
The run lasts about 9.5 s, not the 120 s bound; the dump is removed, not
uploaded.

The function is `0x3dda560..0x3dda77e`. It sets `rdi = rsi + 0x2e`, then
compares that 32-byte value with `strncmp(rdi, <built>, 0x20)` four times, then a
4-byte prefix; `+0x3dda76b` is the `int3` when none match. At the breakpoint
`rsi = 0xd09136b00` (private heap):

```text
BREAKPOINT rsi+0x00: c0 d3 0e d0 f8 7f 00 00  30 30 30 30 30 30 30 30
BREAKPOINT rsi+0x10: 2d 30 30 30 30 2d 30 30 30 30 2d 30 30 30 30 2d
BREAKPOINT rsi+0x20: 30 30 30 30 30 30 30 30 30 30 30 30 00 22 30 2e
BREAKPOINT rsi+0x30: 37 35 33 22 2f 3e 0d 0a 09 09 09 09 3c 66 4b 69
```

The object carries `guid=00000000-0000-0000-0000-000000000000` at `rsi+0x08`,
and the 32 bytes the check reads (`rsi+0x2e`) are the crash-context text
`0.753"/>\r\n\t\t\t\t<fKi…`. The Backtrace parameters confirm the PC host has
no console identity: `TitleID: unknown`, empty `device.model`, `xbox.id` and
`xbox.family`, `xbox.os.version: 0.0.0.0`, `guid` all zeros. The check fails
because that value is not one of the four expected keys. The rip is not chased
(the obfuscated constants are not decoded) and no console identity is
synthesized.

It is independent of the scatter: it fires in run 110 as the second breakpoint
and in run 112 as the only one, so clearing the scatter does not clear it.

## Frame question

Run 110 and run 112 agree:

- `Queue.ExecuteCommandListsX` is called **once** (`+0x248268f`) and returns
  `E_NOTIMPL`; `Queue.PresentX` is called once (`+0x24824c7`) and returns
  `E_NOTIMPL`.
- Draws 0, dispatches 0, copies 0. `D3D12-STREAM frame=1 lists_frame=585
  calls_frame=602`; `frame=2 lists_frame=40`; `frame=3 lists_frame=0
  calls_frame=78`; every frame `draws_frame=0`.
- So the title **records** command lists and **calls** submit/present, but the
  recorded lists contain only state setters; there is no draw to gate. The call
  that stops the frame before a draw is `Queue.ExecuteCommandListsX` (then
  `Queue.PresentX`); implementing them alone submits empty lists. The first draw
  needs the title to record one, which it has not done.

## Rules kept

- Only #53 is translated; the 642 others are refused by name; no batch.
- The pack/source-revision rule is unchanged: this change is in `xmem.rs`, not
  the shader source, so the key stays `bacbbd27…`.
- #52 stays on the bitcode path; the colour twin, placed contents and `#344`
  remain open.
