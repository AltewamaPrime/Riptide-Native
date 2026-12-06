title: The 300 s steady-state capture is the current dashboard source (#480 counters, republished 2026-12-05)
date: 2026-12-05
host: Windows, NVIDIA RTX 5070, real D3D12 device (RIPTIDE_D3D12_REAL=1), default environment
command: target\release\examples\run.exe --exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe --cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-wall-404-cache (300 s, default environment)
result: 1,837 presents, 19,499 draws, 1,764 dispatches, 60,735 PSO objects; every present black (nonzero=0), MESH-BIND=0, Game State absent, device removal 0.

# The 300 s steady-state capture is the current dashboard source

```text
run: 300 s default environment (no RIPTIDE_VINPUT, no XUser/XGameSave/XNetworking)
wall: %TEMP%\opencode\riptide-wall-480-300s
counters: sampled every 30 s from the live combined.log (no second GPU run)
```

The newest `## Counters` block before this file came from an early crashed
window (`presents=123`, `draws=370`), so the generated README/status headline
described a run that never reached the steady state. This file republishes the
counters of the 300 s default capture already recorded in
`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md` (Run 480),
which measured the steady state: the mesh-PSO precompile is finite (by ~90 s)
and the title then runs a flat draw/dispatch loop for the remaining 210 s,
with every present still black. The numbers are the ones that run recorded;
nothing is rounded or re-estimated.

Run 480's verdict stands: no `Ms` bind (`MESH-BIND=0`), no `Game State`, no
device removal, 1,837/1,837 presents `nonzero=0` (`hash=0x7f2c361deb0f2325`).

## Counters

- pso=60735
- removed=absent
- presents=1837
- draws=19499
- dispatches=1764
- SetPipelineState=9027
- translated=2671
- native_refused=18
