# Wall harness run 214: first removal is the format-86 SRV; phase guard and slot 25 absent

**`python tools/run-wall.py --timeout 300 --out ... -- target\release\examples\run.exe --exe
<game_scarlett_master.exe> --cache <out>\cache --runner-hash 33DD82...`**, 2026-12-03.

Environment: `RIPTIDE_D3D12_REAL=1`, `RIPTIDE_DEVICE_REMOVED_PROBE=1`,
`RIPTIDE_PHASE_PROBE=1`, `RIPTIDE_LIST_TRACE=1`, `RIPTIDE_NATIVE_PACK=<release pack>`.

## wall-report.md (verbatim)

```markdown
# Wall report

- command: `target\release\examples\run.exe --exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe --cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-wall-2\cache --runner-hash 33DD8297863EA54BCC5EAF263897E7D9E6861FD6651C15256271C9FFBA135EA7`
- cwd: `C:\Users\Nix\Desktop\VIctory-research\repos\riptide-native`
- result: exit 2147483651
- duration: 11.50s
- log: 79289 line(s)

## Counters

- pso=absent
- removed=absent
- presents=22
- draws=0
- translated=absent
- native_refused=absent
- SetPipelineState=absent
- Game State: absent
- D3D12-PRESENT image: 22 line(s), last: D3D12-PRESENT image tid=23736 width=3840 height=2160 bytes=33177600 nonzero=0 equal=true psnr_db=inf hash=0x7f2c361deb0f2325 plane_hash=0x7f2c361deb0f2325

## Walls

- last MISSING-CALL: absent
- last BREAKPOINT: BREAKPOINT frame 9 0x7ff97f6d9c5c 0x7ff97f6d9c5c
- first DEVICE-REMOVED: DEVICE-REMOVED-TRANSITION first=true label=Device.CreateShaderResourceView tid=21056 before=0x00000000 after=0x887a0001 (DXGI_ERROR_INVALID_CALL)

## Triage

verdict: E_NOTIMPL wall
```

## What the report means

- The first removal bracket is `Device.CreateShaderResourceView`: `S_OK -> 0x887A0001`
  on the same call. Its description is the format-86 stand-in's 6-word rewritten copy:
  `words=[0000001c, 00000004, 00001688, 00000000, 00000000, 00000001]` with
  `resource_format=0x1c`, `title_format=0x56`. A PC TEXTURE2D SRV description is seven
  words; word 6 (`ResourceMinLODClamp`) is outside the stack copy.
- `PHASE-GUARD` hits = 0 (the "phase-guard" text in the log is the install line) and
  `D3D12-LIST pipeline` calls = 0. The title never reaches the `0x31d50` guard or the
  slot-25 `set_pipeline` path in this run.
- `tools/triage.py` returns `E_NOTIMPL wall` because the last calls after the removal
  show `CreatePlacedResourceX 0x80004001` twice; that is the host `CreateCommittedResource`
  refusing because the device is already removed, a consequence, not the cause.
- The title's crash reporter then exits with `0x80000003`; the crash log records
  Game Init/Frame 0.
