command: a direct run kept its Breakpad minidump; the stream was parsed offline (code, address, module list) and the title image disassembled at the reported RVA; followed by runs through the wrapper with -RealDevice
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the boot int3 needs RIPTIDE_D3D12_REAL to be absent (it does not occur with the real device); the account row is built; the frame-1560 crash is still unidentified
title: A boot int3 that only appears without the real device, and a row that is built

```text
without RIPTIDE_D3D12_REAL   RegisterClassExA("sgaWindowClass") -> 0 -> int3 at +0x19f4f58
with    RIPTIDE_D3D12_REAL   RegisterClassExA -> atom 49726, last_error 0; boot proceeds
ACCT                         row init, tracker and row update all fire
frame count                  1560 before the next dump, no first-chance record
```

# A boot int3 that only appears without the real device, and a row that is built

## The dump and the assert

The runner deletes Breakpad dumps, so the runner was started directly
(`run.exe --exe <title> --cache <dir>`) and the `.dmp` was kept. The exception
stream names the fault exactly:

```text
exception code=0x80000003 address=0x7ff8fc634f58
  in riptide-image-b99f876b74d4a77f.dll +0x19f4f58
```

`0x19f4f58` is a deliberate `int3`: `call 0x2478440` / `test al,al` /
`jne` / `int3`. `0x2478440` builds a `WNDCLASSEX` (cbSize `0x50`, style `3`,
`hbrBackground 6`) and calls the import slot at `0x6793c58`:

```text
ext-ms-win-rtcore-ntuser-window-ansi-l1-1-0.dll  RegisterClassExA
class name: 0x677b672  "sgaWindowClass"
```

## It is a run-configuration artefact, not a window bug

A hook on the instruction right after that call (`0x24784db`, where `ax` holds
the returned atom) gives:

```text
direct run, no RIPTIDE_D3D12_REAL     register fails        -> int3
run-bounded -RealDevice               REGCLASS-CHECK atom=49726 last_error=0
```

`run-bounded -RealDevice` sets `RIPTIDE_D3D12_REAL=1`, and every direct run in
this session had omitted it. Without a real device the title's own D3D/window
bring-up fails and it asserts; with the real device the class registers and boot
continues. The earlier statement in this file's first version - that the
title's own window path never runs - is withdrawn for the same reason.

## The white window was boot, not a broken present path

Frames were captured at 20, 35, 50, 65 and 80 s of a real-device run and were
white. That run was still in shader translation at roughly frame 100 by 80 s
(the same phase takes ~150 s to reach the movie), so those captures show boot,
not the present path. They do not establish that the stand-in window never
receives the title's output.

## The account row does get built

In a 300 s run with only the three account hooks:

```text
ACCT-HIT n=0 site=acct-init     rcx=0xd073cde00
ACCT-HIT n=1 site=acct-row      rcx=0xd0734b010
ACCT-HIT n=3 site=acct-tracker  rcx=0xd0d4b0f60
```

`0x27edf20`, `0x27ee220` and `0x27ee380` all run. The earlier "zero hits in
every run" was a run-length artefact: those runs died at frame ~105.

## The remaining crash

The longest run so far reached frame 1560 and then produced a Breakpad dump with
no first-chance record and with the `int 29h` site already converted to `int3`
and silent. It is therefore neither the hook-byte write fault nor that fast
fail. A direct real-device run now keeps the dump so the exception stream can
name it.

## Next

1. Parse the frame-1560 dump: exception code, address, module.
2. Keep `RIPTIDE_D3D12_REAL=1` in every future diagnostic run; a run without it
   measures a different, failing boot path.
