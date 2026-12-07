command: RIPTIDE_VINPUT=1 RIPTIDE_XUSER=1 RIPTIDE_XNETWORKING=1 RIPTIDE_XGAMESAVE=1 RIPTIDE_XNETWORK_LEVEL=internet tools/run-bounded.ps1 -TimeoutSeconds 300; python -P title-564-dis.py; python -P title-564-guards.py
date: 2026-12-06
host: Windows 11 x64; Rust 1.98.1; title image riptide-image-b99f876b74d4a77f.dll; Python 3.13 pefile+capstone
result: all seven gated pairs share the creation caller game_scarlett_master.exe+0x2479a8d and frame 4 +0x2479f21; no pair is missing; the shared function carries two readable guards, cmp byte [0x98f90b4],2 (sete [0x75e1a93]) and cmp byte [[0x875a900]+0x18],0 / jne 0x2479e72, so the UI/world distinction is not the creation caller
title: Run 564 - the six world PSOs and the UI pass share the creation caller; the shared init carries the state guards at 0x98f90b4==2 and [0x875a900]+0x18==0

# Run 564 - the six world PSOs and the UI pass share the creation caller; the shared init carries the state guards at 0x98f90b4==2 and [0x875a900]+0x18==0

## Method

```bash
RIPTIDE_VINPUT=1 RIPTIDE_XUSER=1 RIPTIDE_XNETWORKING=1 RIPTIDE_XGAMESAVE=1 RIPTIDE_XNETWORK_LEVEL=internet tools/run-bounded.ps1 -TimeoutSeconds 300
python -P title-564-dis.py
python -P title-564-guards.py
```

The success line now carries `from={describe_caller()}`, and the gated
`RtlCaptureStackBackTrace(0, 5, ...)` runs once per distinct `(first, ps)` for
the six world pairs plus `5441/3032`. Read-only; the run survived the full
300 s (1,035 presents/1,036 frames, no `INSERT-FAULT`, `0xc0000374`, Breakpad
or Access violation). All six world PSOs still bind/draw 0 times and
`Game State` is absent; the 60/156 tint/black cycle runs black 1-492,
transition 493-495, tint 496-588, then 60/156 through 1,035.

## Backtrace table

All seven gated pairs return the same five frames; caller offsets are title
image RVAs (`riptide-image-b99f876b74d4a77f.dll`, base `0x7ffe92520000`):

| pair | `from=` caller | frames |
|---|---|---|
| `4941/8925` | `+0x2479a8d` | `0x7ff62a19cdf5, 0x7ff62a1c92a7, 0x7ff62a1948bd, 0x7ffe94999a8d (+0x2479a8d), 0x7ffe94999f21 (+0x2479f21)` |
| `6413/6372` | `+0x2479a8d` | same |
| `9230/18273` | `+0x2479a8d` | same |
| `6721/20905` | `+0x2479a8d` | same |
| `13207/20335` | `+0x2479a8d` | same |
| `6721/7493` | `+0x2479a8d` | same |
| `5441/3032` | `+0x2479a8d` | same |

Frames 0-2 are loader-side (`describe` returns them raw, not the title image);
frames 3-4 are the title image. The six are created once each and the UI pass
102 times, every creation `from=+0x2479a8d`; the UI/world distinction is
therefore **not** a distinct creation caller.

## Disassembly around the shared caller

The creation return `+0x2479a8d` sits in a pipeline-stream/init function whose
`call qword ptr [rax + 0x78]` sites at `0x2479a83`/`0x2479a9a` are the device
pipeline creates. The caller `+0x2479f21` is the return from the same
init. Two readable guards are near the creation path:

- `0x2479986`: `cmp byte ptr [rip + 0x747f727], 2` -> global at RVA
  `0x98f90b4` (`.data`) compared to **2**; the flags survive the
  `vcvtsi2ss`/`vdivss`/`vcvttss2si` sequence, and `0x24799bb` `sete byte ptr
  [rip + 0x51680d1]` writes the result to RVA `0x75e1a93`. This is a global
  state byte (value unknown in the dumped `.data`), materialized as
  `global[0x98f90b4] == 2`.
- `0x2479e4f`: `cmp byte ptr [rcx + 0x18], 0`, then `0x2479e53`
  `jne 0x2479e72`; `rcx` is the object pointer loaded from global RVA
  `0x875a900`. Nonzero goes to `call qword ptr [rax + 0x88]` at `0x2479e7a`;
  zero writes the two constants at `0x2479e55..0x2479e6c` and jumps to
  `0x2479e80`. This is an object byte field at **object+0x18** compared to
  **0**.

## Answer

The first branch is not met as stated: the six do **not** have a creation caller
distinct from the UI pass; all seven share `game_scarlett_master.exe+0x2479a8d`
with caller `+0x2479f21`. The backtrace is readable, not opaque, and no pair is
missing. The readable state operands in the shared init are the global byte
`0x98f90b4 == 2` (stored to `0x75e1a93`) and the object byte
`[0x875a900]+0x18 == 0` (branch `jne 0x2479e72`). These are the condition
candidates; the creation path itself has no UI-vs-world guard.

## Proposed minimal read-only observation

At frame 900, read three title-image bytes through the existing read-only
XMem/RUNTIME-WATCH path (runtime address = image base + RVA), without patching:
`0x98f90b4` (expected 2 for the guarded state), `0x75e1a93` (the stored
`==2` result), and `[[0x875a900]+0x18]` (the object field that selects the
`jne 0x2479e72` path). If `0x98f90b4 != 2` or `[[0x875a900]+0x18] != 0`, that
state is the non-world path; if both match and the six still do not bind, the
next trace is the per-frame bind selection, not the creation.

