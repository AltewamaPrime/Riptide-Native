command: tools/run-bounded.ps1 -TimeoutSeconds 160 -RealDevice with RIPTIDE_USER_STABLE=1 RIPTIDE_XPACKAGE=1 RIPTIDE_ROW_PROBE=1 RIPTIDE_ACCOUNT_PROBE=1 RIPTIDE_VINPUT_MENU=1 RIPTIDE_PRESENT_DUMP_AT=900
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the run froze the whole machine at frame 121 (Kernel-Power 41 and EventLog 6008, no bugcheck, no display TDR event); the watchdog was added so an unattended run cannot leave a black desktop
title: The title can freeze the machine, not only the device (#1388)

```text
tools/run-bounded.ps1 -TimeoutSeconds 160 -RealDevice with RIPTIDE_USER_STABLE=1 RIPTIDE_XPACKAGE=1 RIPTIDE_ROW_PROBE=1 RIPTIDE_ACCOUNT_PROBE=1 RIPTIDE_VINPUT_MENU=1 RIPTIDE_PRESENT_DUMP_AT=900
```
# The title can freeze the machine, not only the device

A run that had survived 1,000+ frames in earlier configurations froze the host at
21:15:44 and the desktop had to be power-cycled. This is the worst shape of the
present-path fault so far and it changes how runs are scheduled.

## Evidence

| source | value |
| --- | --- |
| loader log | last line `D3D12-PRESENT frame=121`, 21:15:44, no `Present failed`, no exception |
| Kernel-Power | event 41, "rebooted without cleanly shutting down first" |
| EventLog | event 6008, "previous shutdown at 21:16:25 was unexpected" |
| BugCheck | none (event 1001 absent) |
| display provider | no TDR event (4101) for the window |

So the system stopped responding without a bugcheck and without a logged driver
reset: the loader never observed a device removal, because the freeze happened
first.

## What differed

The only change in that binary was `RIPTIDE_USER_STABLE=1` (one user handle for
every add, still valid after close, matching the reference). Runs that reached
1,000+ frames did not use it. That is a correlation, not a proven cause: the same
intermittent hang has been seen at frames 635 and 1,021 without it.

## Mitigation

`RIPTIDE_WATCHDOG=<seconds>` (default 60, `0` disables) starts a thread that exits
the process when `presents()` stops advancing. It cannot save a driver-level
freeze, but it covers the far more common case where the title stops presenting
while the desktop is still responsive.

## Consequence for scheduling

- Unattended GPU runs stay paused until the freeze is characterised under
  supervision; the account and virtual-input experiments can be re-run then.
- The stable-handle path stays gated and off by default.
- CPU-only work (code, tests, evidence, triage) continues meanwhile.

## Counters

| metric | value |
| --- | --- |
| frame at freeze | 121 |
| earlier hangs, same issue | frames 635, 635, 1,021 |
| bugchecks | 0 |
| TDR events | 0 |
| watchdog default | 60 s |
