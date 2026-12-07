command: four live runs of the retail title through the loader with RIPTIDE_UI_HOOK probes, plus static reads of 0x1621ae0/0x1621a70/0x5b61000/0x48c90 and the Windows Application log
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the engine VFS is mounted and resolves every scheme; platform:/data/gameconfig loads with a handle; the intermittent frame-100 crash is inside the loader harness, not the title's allocator
title: The VFS resolves, gameconfig loads, and the frame-100 crash is ours

```text
VFS-OPEN  0x48c90          paths resolve for packcache:, common:, audio:, platform:, platformcrc:, memory:
GAMECONFIG 0x5b6104d       handle=0xd0158a0a0 count=1 status=4   (the load succeeded)
WER 1000                  faulting module run.exe  exception 0xc0000005  offset 0x13ac5
FIRST-CHANCE AV           write to <title base>+0x538d410 (our INT3 hook byte) from run.exe
```

# The VFS resolves, gameconfig loads, and the frame-100 crash is ours

Three earlier conclusions do not survive this run. Each one had been built on a
guessed structure rather than a measured one, and the corrections change where
the front end's problem is.

## The VFS is mounted and resolves

Hooking the engine's path lookup `0x48c90` (`RIPTIDE_UI_HOOK=1`, site 42) prints
the requested strings. They are ordinary asset paths, not garbage:

```text
packcache:/config.dat
packcache:/install.dat
common:/data/version.txt
audio:/config/packlist_rel.txt
platform:/data/gameconfig.zmt
platform:/data/language_sheets.zmt
platform:/shaders/v2/fxdb/sga_xbsx_final_init.fxdb
memory:$00007FF900E20870,32896,0:helvetica dds file
common:/data/ModelTags.meta
platformcrc:/data/startup.zmt
```

So `packcache:`, `common:`, `audio:`, `platform:`, `platformcrc:` and `memory:`
are all mounted. The title also opens `G:\appdata0.rpf`, `G:\common.rpf` and
`G:\movies.rpf` through DStorage, which is where that content lives.

The first attempt at this probe printed garbage because `0x1621ae0` does **not**
take the path in `rdx`. Its prologue is

```text
mov rdi, r9 ; mov r15, r8 ; mov rbx, rdx ; mov r14, rcx
call 0x643cd0
lea  r8, [rip+table] ; mov rcx, rax ; mov rdx, r15 ; call 0x48c90
```

so it forwards its **third** argument to the lookup. The path is `r8` here and
`rdx` at `0x48c90`. Reading `rdx` printed the out-struct.

## gameconfig loads

`0x5b61000` zeroes the out struct, calls `0x1621a70(ctx, "Content", "zmt", out)`
which formats the path and calls `0x1621ae0`, then returns `[out+0x78] != 0`.
A hook at `0x5b6104d` (the `mov rax,[rsi]` after the call, where `rsi` still
holds the out struct) measures the result:

```text
GAMECONFIG n=0 out=0x4e819ff530 handle=0xd0158a0a0 count=1 status=4
```

The handle is non-null and the count is 1, so `platform:/data/gameconfig` is
read successfully. The earlier statement that this load returns status 0 - and
that `platform:` is never mounted because the mount API `0x2574a40` never runs -
is withdrawn: the lookups above and this handle are direct evidence against it.

## The frame-100 crash is in the harness

Windows Error Reporting for the crashing runs:

```text
Faulting application name: run.exe
Faulting module name: run.exe
Exception code: 0xc0000005
Fault offset: 0x0000000000013ac5
```

The 25 MB minidump the title's Breakpad handler writes is not the title
crashing: our own process faults. And the fault that used to reach the vectored
handler had the same shape - an access violation whose target was the byte we
had patched:

```text
EXCEPTION first code=0xc0000005 rip=<run.exe> info0=0x1 info1=<base>+0x538d410
```

`0x538d410` is a hook site (`set_byte(address, 0xCC)`), and `info0=0x1` says the
fault was a **write** to that byte. `set_byte` toggled the page protection on
every write:

```text
VirtualProtect(byte, PAGE_EXECUTE_READWRITE); write; VirtualProtect(byte, old)
```

`restore_hook` writes the original byte before a single-step and `reinsert_hook`
writes `0xCC` after it, on whichever thread took the trap. One thread's
restore-to-read-only landing between another thread's make-writable and its
store is a write fault on the hook byte itself - exactly the measured record.
The protection is now taken once and the page left writable; the fault signature
is gone from subsequent runs.

A second crash remains, without a first-chance record, and WER places it in
`run.exe` as well. It is not yet located; the next instrument is a raw
`WriteFile` line at the top of the vectored handler, because a fault raised
inside the handler is not delivered back to it and leaves no log.

## What this reframes

- The front end is not blocked on a missing mount, and `gameconfig` is present.
- The intermittent early crash is a harness defect, so it is ours to fix rather
  than a title invariant to work around.
- The draw stream at the last good frame reports 331 draws with 5.53 lists per
  frame, so the front end is rendering a real scene, not a black frame.

## Next

1. Locate the remaining `run.exe` fault with the raw handler line and the
   backtrace hook already present.
2. Re-measure the account row with `RIPTIDE_UI_MGR` on a run that survives.
3. Re-read the scene host lists with the corrected structure offsets rather than
   the ones guessed earlier.
