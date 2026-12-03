# The slot-57 preload does not match any stream PSO

**Run 172, 2026-12-03.** Release pack `riptide-native-ui-release.hsh`;
`RIPTIDE_PSO86_DUMP` captured the written streams.

## The 102 PSOs are 24 distinct written layouts

The 102 `D3D12-PSO graphics object=` creations resolve to 24 distinct stream
descriptions:

```text
empty input        VS 992  / PS 964
POSITION           VS 1016 / PS 1088
COLOR + POSITION   VS 1192 / PS 1452
POSITION           VS 1128 / PS 1244
```

**None has TEXCOORD.** Every captured shader is DXBC (`44 58 42 43`).

## The preload is a different pipeline

Slot-57's 0x1c8 description:

```text
w[0]  root signature (console VA)
pair0 388-byte console register state (PM4, undecoded)
pair1 188-byte input layout: POSITION, COLOR, TEXCOORD (3 elements)
pair2/3 512-byte console machine code + metadata (VS)
pair4/5 512-byte console machine code + metadata (PS)
```

The differences are not a match:

- **shader pair:** 512-byte console machine code (`2e 8d 80 d5 …`) versus the
  stream's DXBC (`44 58 42 43`, 992-1452 bytes);
- **input layout:** three elements including TEXCOORD versus the streams' empty,
  POSITION-only or COLOR+POSITION;
- **state:** the preload's topology, RT format, blend and depth are in the 388-byte
  PM4 block, which stays undecoded; the streams are Triangle / RT-87.

Mapping slot 57 to a stream PSO would hand the title a pipeline with a different
vertex input and different shaders; that is a guess, not a duplicate. No mapping
was made and the 388-byte block was not decoded.

## Consequence

The title records no draw list (run 171: `draw-capable=0`, `SetPipelineState=0`,
`Draw=0`). The preload cannot be satisfied from the written pipelines; the
remaining candidate gate is the initialization held up by the compute misses
(hundreds of `Cs` `E_FAIL`), not the queue and not a mismatched mapping.

## Next

1. Identify the critical compute prepare on the path before the draw (one or a
   few, not all 612), and whether the title waits on it; translate one and
   re-run.
2. Or capture a stream pipeline with the three-element layout if the title
   creates one; only then map the preload.

## Rules kept

- Release/profile-matched pack; #53 unchanged; #88 open.
- Slot pin, allocator fix, flag-1 deviation, `#52`, colour twin, placed contents,
  `#344`, `#447` and the debug-layer gap unchanged.
- `+0x3dda76b` recorded, not chased.
