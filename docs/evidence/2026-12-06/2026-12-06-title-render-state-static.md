command: python pefile/capstone static inspection of riptide-image-b99f876b74d4a77f.dll and the Run 561/562/563 logs; no title run or patch
date: 2026-12-06
host: Windows 11 x64; Python 3.13 with pefile/capstone/lief; no IDA, Ghidra or radare2
result: the six world/G-buffer PSO and 5441/3032 UI creation callers are not in the logs; the only graphics-PSO caller offsets are the boot failure 0x247757e and the failed-stream 0x2479a8d; the dumped image has no readable .rdata/.data strings and only 401 .pdata entries that miss those RVAs, so the render-state condition is opaque without a success-path caller/backtrace
title: Title render-state static check: six/UI PSO creation callers missing, dumped image not fully analysable

# Title render-state static check: six/UI PSO creation callers missing, dumped image not fully analysable

## Method

```bash
python -P C:\Users\Nix\AppData\Local\Temp\opencode\title-563-inspect.py
python -P C:\Users\Nix\AppData\Local\Temp\opencode\title-563-funcs.py
```

## Question

What condition makes the title bind the six world/G-buffer PSOs (`4941/8925`,
`6413/6372`, `9230/18273`, `6721/20905`, `13207/20335`, `6721/7493`) instead
of the UI pass `5441/3032`, and can it be observed without changing behaviour?

## What the logs contain

- The graphics-PSO success line logs object, root, stage, `first`, `ps`, RTV,
  DSV, targets and topology, but no caller
  (`crates/riptide-loader/src/hle/d3d12_xs.rs:3832`). The creation callers of
  the six pairs and `5441/3032` are therefore **not in Runs 561/562/563**.
- The only graphics-PSO caller offsets in the captured runs are failure paths:
  - `game_scarlett_master.exe+0x2479a8d` from `D3D12-PSO graphics stream failed
    hr=0x80004001 size=688 ... from=...` in Runs 525/527/528
    (`crates/riptide-loader/src/hle/d3d12_xs.rs:3319`). This is the boot PSO
    stream probe, not the six/UI success creation.
  - `game_scarlett_master.exe+0x247757e` from the failure census
    `Device.CreateGraphicsPipelineStateX` boot probes in Run 563. This is the
    generic create call, not the six/UI success creation.
- Compute-PSO creation does log a caller (`riptide-image-2d3fbea0ca5034e7.dll+
    0xc96b0` etc.); graphics creation does not. The DUMP-WRITE frames are the
  Breakpad dump path (`riptide-image-b99f876b74d4a77f.dll+0x55e95e8`,
  `+0x55e8b9f`), not the PSO creation.

## Static map of the known offsets

Image `riptide-image-b99f876b74d4a77f.dll`: PE64, base `0x140000000`, `.text`
`0x1000..0x5f4f966`, `.rdata` `0x5f41000`, `.data` `0x67e2000`, `.pdata`
`0xabcf000`.

- `0x247757e`: no `.pdata` entry. The bytes are `int3` padding immediately
  before `0x2477580..0x24775aa`, a small helper that calls `0x1d71fd0` then
  `0x4d9cd30` with size `0xe8` and returns its `rcx` (refcount/release shape).
  The failure caller is a thunk/padded return, not a renderer function.
- `0x2479a8d`: no `.pdata` entry. It is inside a large init/stream function
  that calls `0x5a55300` with `0x80`/`0x1000`/`0x800` sizes and `0x5cac700`,
  `0x5eb3140`, `0x1f77b20`/`0x1f77bb0`/`0x1f77c40`; the boot PSO-stream/init
  path, not the six/UI creation.
- The image's `.rdata` and `.data` contain **0** ASCII or UTF-16 strings
  (encrypted/empty), the `.pdata` table has only **401** entries and does not
  cover the caller RVAs, and the image has no symbols. With no IDA, Ghidra or
  radare2 in this environment (only `pefile` + `capstone`), the render-state
  enum, field and compare are not recoverable from this dump.

## Answer

The decision is opaque without a live trace. The missing trace is the
**success-path caller/backtrace of the graphics PSO creation** for the six
pairs and `5441/3032`: the existing logs only carry the failed-stream caller
`0x2479a8d` and the boot failure `0x247757e`, neither of which is the six/UI
success creation. The dumped image is also not fully analysable: no readable
`.rdata`/`.data`, sparse `.pdata`, no symbols and no disassembler beyond
`pefile`/`capstone`.

## Proposed minimal read-only observation

Add a one-shot, read-only `from=` plus one `RtlCaptureStackBackTrace` frame at
the `D3D12-PSO graphics` success path (the same backtrace facility the
DUMP-WRITE path already uses), gated to the six `(first, ps)` pairs and
`5441/3032`. It logs the renderer caller RVAs once per pair; no patch and no
value change. Map those RVAs to functions in the runtime image, then read the
branch operand/state field they test at frame 900 through a read-only watch
(the existing RUNTIME-WATCH/XMem read path), not a patch. That names the
condition; the current dump cannot.

