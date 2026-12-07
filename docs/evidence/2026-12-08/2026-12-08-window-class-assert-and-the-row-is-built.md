command: a direct run kept its Breakpad minidump; the stream was parsed offline (code, address, module list) and the title image disassembled at the reported RVA
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the title's own window-class registration fails and it traps at a deliberate int3; the account row does get built and ticked once a run lasts long enough
title: The title traps on a failed window-class registration, and the row does get built

```text
minidump     exception 0x80000003 (breakpoint) at riptide-image +0x19f4f58
0x19f4f54    test al, al ; jne 0x19f4f59 ; int3
0x2478440    builds a WNDCLASSEX (cbSize 0x50, style 3, hbrBackground 6)
0x24784d5    call [0x6793c58]  = ext-ms-win-rtcore-ntuser-window-ansi / RegisterClassExA
class name   0x677b672 "sgaWindowClass"
ACCT         row init, tracker and row update all fire in a long run
```

# The title traps on a failed window-class registration, and the row does get built

## How the crash was identified

`run-bounded` deletes the Breakpad dump, so the runner was started directly
(`run.exe --exe <title> --cache <dir>`) and the `.dmp` was kept. A small parser
reads the exception stream and the module list:

```text
exception code=0x80000003 address=0x7ff8fc634f58
  in riptide-image-b99f876b74d4a77f.dll +0x19f4f58
```

`0x80000003` is a breakpoint, not an access violation, and the exit code
`0x80000003` matches. So the run ends on an `int3` that nothing handles.

## It is a deliberate assertion

```text
0x19f4f4a  call 0x24781d0
0x19f4f4f  call 0x2478440
0x19f4f54  test al, al
0x19f4f56  jne  0x19f4f59
0x19f4f58  int3
```

`0x2478440` builds a `WNDCLASSEX` on the stack - `qword0 = 0x0000000300000050`
(cbSize 0x50, style `CS_VREDRAW|CS_HREDRAW`), the window procedure pointer at
`+8`, `hInstance` at `+0x18`, `hbrBackground = 6` (`COLOR_WINDOW+1`), the class
name at `+0x40` - and calls the import slot at `0x6793c58`:

```text
ext-ms-win-rtcore-ntuser-window-ansi-l1-1-0.dll  RegisterClassExA  slot 0x6793c58
class name: 0x677b672  "sgaWindowClass"
```

The call returns `ax = 0` and the title asserts. This is the title's own window
registration failing, not a render bug.

## Why this matters more than the frame-780 crashes

This run did **not** set `RIPTIDE_PRESENT_WINDOW`. Every run that reached a few
hundred presents *did* set it: our stand-in window means the title's own window
path never runs. The stand-in window stays blank white for the whole run
(captured at 20, 35, 50, 65 and 80 s), and the last stream line reports
`PLANE-PAIR ... last_ui=0x0`.

So the sequence is: the title's real window creation fails in our environment,
we substitute a window that never receives its output, and the front end is
inspected through a path the title does not actually use.

## The account row does get built

In a 300 s run with only the three account hooks:

```text
ACCT-HIT n=0 site=acct-init    rcx=0xd073cde00
ACCT-HIT n=1 site=acct-row     rcx=0xd0734b010
ACCT-HIT n=3 site=acct-tracker rcx=0xd0d4b0f60
```

`0x27edf20` (row init), `0x27ee220` (tracker) and `0x27ee380` (row update) all
run. The earlier "zero hits in every run" was a run-length artefact: those runs
died at frame ~105, before the row is built.

## Next

1. Find why `RegisterClassExA("sgaWindowClass")` fails: log the return value and
   `GetLastError` for that import, then make the title's own window path work
   instead of standing in for it.
2. Re-run the UI probes with the title's window path, not the stand-in.
3. Keep the minidump parser: every future Breakpad dump now yields the faulting
   RVA without a debugger.
