command: live runs of the retail title through the loader (gt-fix-1, samp-2, off-1, dbg-1, shot-2), a 250 ms dbghelp-symbolized stack sampler, the run's own FRAME-COST and present counters, and an external memory reader sampling LARP's globals
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the account signs in and the front end presents at 30 fps; a press starts the game and a placed SRV whose mip range exceeds its resource removes the device, with a second invalid view field still under test
title: The account signs in and the front end runs at 30 fps

```text
run        change vs the previous run                    median frame   frame 300   end
gt-fix-1   sign-in fixed (9a2a26c5)                      120 ms         ~46 s       device removal, frame 761
off-1      stderr off the title's threads (a79246ab)     33.31 ms       18.2 s      device removal, frame 321
LARP       the same title under the oracle              33.3 ms        n/a         stays in the front-end wait loop
```

# The account signs in and the front end runs at 30 fps

## Confirmed: the account signs in

1. **The title's provider fill wants a null `gamertagUsed`.** The fill at
   `+0x3db1225` calls `XUserGetGamertag(user, 0, 0x15, buf, NULL)`. We returned
   `E_POINTER` for the null fifth argument, but the GDK marks `gamertagUsed`
   `_Out_opt_`, so the call is legal.
2. **One rejected call broke the whole chain.** With `E_POINTER` the provider
   name node stayed empty, the gamertag method at `+0x5bdd640` reported length 0,
   the record fill at `+0x583e6e0` failed, and the sign-in bit copy-back at
   `+0xe79a6e` never ran.
3. **Accepting the null closes the chain.** Commit `9a2a26c5`
   `fix(xuser): accept a null gamertagUsed in XUserGetGamertag`. Run `gt-fix-1`:
   record fill `al=1`, copy-back 1x, publish 2x, `mode=0`, word `0xa7` bit 1
   `true` at frame 96. The title is signed in before the front end is visible.
4. **The measurements that led there.** Record fill returned 0 in 47/47 calls;
   provider `signed-in=1` in 87/99 polls, `id=1` in 48/48, gamertag getter 0 in
   48/48, name table count 4, slot 0 non-null, and the 24 name bytes all zero in
   39/39.

The oracle (LARP) signs in during main state 1 at about 7 s, measured by an
external read of its globals: state 1 at `t=7` with `mode 0` and word `0x22`,
then state 3 from `t=9` to the end of the 160 s run.

## Confirmed: the front end runs at 30 fps

1. **The boot time was logging, not the GPU.** Stack samples (run `samp-2`, a
   250 ms sampler symbolized with dbghelp) put the title's render thread in
   `NtWriteFile` under `eprintln!` for 49 of 99 samples; the GPU wait was 4-5 ms
   of a 114-185 ms frame.
2. **Offloading stderr is the fix.** Commit `a79246ab` `perf(boot): take stderr
   off the title's threads; ask for a 1 ms timer`. Run `off-1`, whose only change
   against `gt-fix-1` is this commit: median frame 33.31 ms (30 fps), frame 300
   at 18.2 s (was about 46 s), `FRAME-COST gpu_wait` 0.9-1.0 ms. The run
   presented 322 times before the device removal ended it at frame ~322; that is
   a truncated run, and its length is not progress.
3. **30 fps is what the title asks for.** The oracle presents at 30.0 fps
   (median 33.3 ms, p99 33.8 ms) inside the same front-end wait loop at
   `+0x21b7089`: `Sleep(33)` plus a pump until slot 4 of the five-stage tracker
   at `0x78AC9C8` is stamped. The oracle stays in that state for the whole run,
   so this is the normal front end, not a stall.
4. **The 1 ms timer alone is minor.** It moved the median 120 -> 114 ms. The
   stderr pipe (16 MiB, drained by one thread) is what took it to 33 ms.

Not done: 1% lows are still poor, p99 745-1053 ms during boot hitches.

## Disproved today, with what replaced them

- **"PSO creation is the black boot."** Lazy PSO deferred 58,927 creates and
  only 6 materialised, and the timeline barely moved; a host create is about
  0.07 ms per call. Replaced by the logging bottleneck above.
- **"Series S versus X console mode blocks sign-in."**
  `RIPTIDE_CONSOLE=series-x` changed the mode word but not the sign-in. Replaced
  by the null `gamertagUsed`.
- **"The front-end wait loop gates the account."** The oracle sits in that same
  loop (`+0x21b7089`) and is signed in before it.

## Confirmed: the void placed SRV asks for more mips than the resource has

Confirmed symptom: after sign-in a controller press starts the game (the user
heard the intro start; the scripted pad pressed `0x20`) and 10-20 s later the host
D3D12 runtime removes the device:

```text
D3D12: Removing Device.
GetDeviceRemovedReason 0x887a0001 (DXGI_ERROR_INVALID_CALL)
Breakpad handler exits
```

Reproduced in four earlier runs (`gt-fix-1` frame 761, `dbg-1` frame 754, `off-1`
frame 321, `shot-2` frame 344) and again in `placed-1` and `clamp-1`.

The last host call before the removal is the void `CreateShaderResourceView` for a
placed SRV (`CreatePlacedSRVX`, caller `game_scarlett_master.exe+0x4ecc821`),
named by run `placed-1` with `RIPTIDE_PLACED_PROBE`. Its view record is a
Texture2D of format 28 with `MipLevels=15` on a one-mip 32x16 resource. D3D12
requires `MostDetailedMip + MipLevels <= resource mips`, so that call is invalid
and the runtime removes the device.

`clamp_srv_mips` (written, uncommitted) clamps the range to the resource: run
`clamp-1` logged `mip range clamped ... 15 -> 1` twice, then `15 -> 10` on a
512x512 BC7 view. The title passed every view in that run, but the device was
still removed right after the BC7 view.

## Under test: a second invalid field in the same view record

The mip clamp is necessary but not sufficient. The next measurement is the rest of
that BC7 view record against its 512x512 resource: format, plane count, dimension
and most-detailed mip. No claim until the field is named.

## Open: the published name (no hypothesis yet)

Confirmed symptom: the published platform name reads "Invalid Name". The writer is
not yet named, so there is no hypothesis to test and no claim here.

## Next

1. Keep `clamp_srv_mips` and read the BC7 view record (format, plane count,
   dimension, most-detailed mip) against its 512x512 resource; that is the second
   invalid field.
2. Keep the 1% low work separate: measure frame-time p99 with the logging change
   held and the GPU wait as the only variable.
3. Name the writer of the "Invalid Name" platform string.
