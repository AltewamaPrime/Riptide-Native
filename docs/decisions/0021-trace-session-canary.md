# 0021: The `+0x247af2d` span check is a trace-session canary

- Status: accepted (2026-12-02, after run 68)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0002 (page table/XMem), ADR 0003 (ring heap), ADR 0004 (no copy), `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`

## Context

Run 68 stopped at `game_scarlett_master.exe+0x247af2d` in `0x247ad10`, a trace/telemetry
buffer registration called from the initialiser at `0x247942b`. The fault-time values are
`low=0`, `high=0x4000000`, `span=0x4000000`, `global=0`; the check is
`span + global <= 0x1fffff`, so it fails on the span.

The global is at `game_scarlett_master.exe+0x75e6ff0`, in `.data`. The `main_base()` the
runner uses is the title image, not `run.exe`: the module list starts with
`game_scarlett_master.exe` at `main.base()` and `run.exe` is not in it. In run 68 the
title base is `0x7ff8c9ba4000`, so the global is at `0x7ff8d10fcff0`. The word is in BSS
(the `.data` raw bytes end before that RVA).

A full `.text` scan found five direct references to the global: the assert load, two
shutdown comparisons, the shutdown zero, and a callback compare. There is **no** `lea` to
the global, no immediate address, no data pointer to it, and the only store is the
shutdown zero at `0x248d944`. The title image cannot set it nonzero.

## Decision

Treat the assertion as a **canary for a missing console loader/runtime trace session**, not
as a size policy. On the console the session is established before this call and the range
is small; `0x4000000`/`0x5200000` are the not-yet-configured defaults. The title reads a
runtime-provided session pointer; the port does not provide it, so the word is zero and
the canary fires.

Do **not** split the memory model into 2 MiB units or change the D3D12 resource or
descriptor path for this assert.

## Evidence

- Module: `game_scarlett_master.exe`, section `.data`, RVA `0x75e6ff0`, BSS.
- Title base in run 68: `0x7ff8c9ba4000`; assert RIP `0x7ff8cc01af2d`.
- Five direct references; no `lea`, immediate or data pointer; only the shutdown zero.
- Import census: no trace/telemetry entry point; the QAPI providers are the GDK COM
  classes, and the only analytics one (`XSystemAnalyticsImpl`) is stubbed and exposes
  `XSystemGetAnalyticsInfo`, not a trace session.
- `0x5c8f990` registers a callback and the range; it does not modify the range.

## Consequences

- The next step is a **boot instrument**: identify and provide the runtime trace
  session/fixup. If a hardware write watchpoint is used, it only confirms that the title
  never writes the word.
- N1/N2 (page table, ring heap) is not implicated by this assert; do not code a page-table
  split from it.
- No renderer change, no bind copy.
