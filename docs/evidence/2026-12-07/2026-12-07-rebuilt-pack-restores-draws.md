```text
command: target\release\examples\run.exe --exe <title> --cache %TEMP%\opencode\coord-packtest-1
date: 2026-12-07
host: Windows, NVIDIA RTX 5070, real D3D12 device, pack rebuilt from dumps
result: dispatch refusals 4,794 -> 0; draws 0 -> 3,129; the presented plane carries the UI again
```

# The rebuilt pack restores drawing

**Status:** the title leaves the compute-only loop and issues draws again. The
presented plane now carries UI pixels; the remaining visible defect is that only
one triangle of the full-screen UI quad reaches it (a diagonal half).

- Pack: `pack-new-2.hsh` (432,395,782 bytes, 10,879 entries).
- Dump run: `%TEMP%\opencode\coord-dumpmiss-1`, dump `packdump-1` (9,232 files).
- Test run: `%TEMP%\opencode\coord-packtest-1`.
- Frame run: `%TEMP%\opencode\coord-newpack-dump-1`.

## Why the screen was black

Every `Dispatch` was refused:

```text
D3D12-LIST Dispatch without a bound host pipeline (SetPipelineState missing)
  from=game_scarlett_master.exe+0x1236d2 -> E_NOTIMPL
```

because `SetPipelineState` could not find its container:

```text
D3D12-PSO slot67 is not in the pack: ... pipeline <key> (Cs) is not in the pack
D3D12-PSO graphics Vs native console shader: ... (Vs) is not in the pack
```

The old pack (`coord-pack-1.hsh`, 1.04 GB) had no fingerprint sidecar, so the
current merge tool refuses to extend it. A fresh, internally consistent pack was
built from this run's dumps instead.

## Measured

| measure | old pack | new pack |
|---|---|---|
| `Dispatch without a bound host pipeline` | 4,794 | **0** |
| pack misses, compute | 3,903 | 685 |
| draws | 0 (4,909 frames) | **3,129** (665 frames) |
| presented frame bytes nonzero | 0 | 33,163,848 at the peak |

The 685 remaining compute misses are containers the translator cannot process
(2,170 of 9,232 dumps failed: GFX10 untracked high half, malformed FSPX roots).
They are enumerated in `missing-cs-1.json`.

## Building the pack

```text
RIPTIDE_SHADER_DUMP=<dir> RIPTIDE_PSO_LOG_ALL=1
python tools/missing-cs.py --log <stderr> --dump <dir> --manifest missing-cs.tsv
native_pack --merge-manifest --allow-partial <out> <existing> missing-cs.tsv
```

A pack written by the current binary also writes `<pack>.fingerprint`; a merge
into a pack without that sidecar is refused by design.

## Observed after the pack

- `PRESENT_PLANE=1` shows the UI in a **diagonal half** (reproduced twice, seen
  by the user). The readback of such a frame holds exactly 4,147,200 non-zero
  pixels - half of 8,294,400 - each with all four bytes set.
- The default present source (last offscreen target) reports `rtv_draws=0`
  (`OFFSCREEN-PRODUCER`), so presenting it yields black; the plane is the
  resource with content.
- Fractional frame rate (~1.7 fps) is now real pipeline translation work, not a
  spin.

## The pack is tied to the translator fingerprint

Merging master (contributor shader changes: `s_cmov_b32`, `s_cmovk_i32`, ...)
changed `translation_fingerprint()`, and the loader then logged:

```text
NATIVE-PACK STALE FINGERPRINT pack=...pack-new-2.hsh sidecar=...
```

With the pack refused, every compute pipeline fell back to on-the-fly
translation, the binds failed and the title returned to the compute-only loop
(0 draws, 1,094 `Dispatch without a bound host pipeline`). The pack has to be
rebuilt against the same binary that will load it; the sidecar exists exactly to
make that mismatch loud instead of silent.
