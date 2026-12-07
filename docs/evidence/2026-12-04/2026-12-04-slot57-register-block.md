command: python docs/evidence/2026-12-04/2026-12-04-slot57-block-probe.py
date: 2026-12-04
host: Windows 11 Pro 10.0.26200; Python 3.14.5; capstone 5.0.7; PowerShell 7.6.2; offline, no GPU, no title
result: NO-MATCH, retired as not needed; the reference stream parser rejects the first word, the PM4-like prefix is incomplete (48 of 388 bytes), no console register map or packet parser exists, and the written stream (slot 86) carries the fields the current draw path uses.
title: slot-57 pair0, the 388-byte block: format checks and the not-needed proof (#556, claim #818)

# slot-57 pair0, the 388-byte block: format checks and the not-needed proof (#556, claim #818)

Run 161 dumped call 01 of device slot 57 (`0x1c8`,
`DeserializeGraphicsPipelineStateX` in the reference journal). The description
is the root signature plus six pairs:

| pair | length | run-161 meaning |
|---|---|---|
| 0 | 388 (0x184) | console GPU register state |
| 1 | 188 (0x0bc) | input layout, `POSITION`, `COLOR`, `TEXCOORD` |
| 2 | 512 (0x200) | shader 1 machine code |
| 3 | 208 (0x0d0) | shader 1 metadata |
| 4 | 512 (0x200) | shader 2 machine code |
| 5 | 176 (0x0b0) | shader 2 metadata |

The dump lived at `%TEMP%\opencode\pso57`, outside the repository, and only the
first 48 bytes of pair0 were copied into
`docs/evidence/2026-12-03/2026-12-03-native-pso57-description.md:37-39`. The
full 388 bytes are not in this repository, not in the worktree, and not on this
host (searched, see "Sources searched"). The probe therefore pins those 48
bytes and stops at the missing 340 bytes rather than inventing the rest.

## Pinned bytes

```text
0000: 08 d8 05 40 04 00 00 00 60 00 10 00 42 00 02 00
0010: a0 16 05 b5 00 00 00 00 00 00 00 00 00 00 00 00
0020: 00 00 00 00 00 00 00 00 1c 01 4c 00 02 00 00 00
```

As little-endian words:

```text
0x00 0x4005d808   0x04 0x00000004   0x08 0x00100060   0x0c 0x00020042
0x10 0xb50516a0   0x14 0x00000000   0x18 0x00000000   0x1c 0x00000000
0x20 0x00000000   0x24 0x00000000   0x28 0x004c011c   0x2c 0x00000002
```

## Format trials

The probe is
`docs/evidence/2026-12-04/2026-12-04-slot57-block-probe.py`. It has no network
or game-data access and prints `fields: none` when no parser matches.

```text
$ python docs/evidence/2026-12-04/2026-12-04-slot57-block-probe.py
pair0: pinned 48-byte prefix of the 388-byte run-161 pair0
first words: 08 d8 05 40 04 00 00 00 60 00 10 00 42 00 02 00 a0 16 05 b5 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 1c 01 4c 00 02 00 00 00
length: 48 bytes; first word: 0x4005d808
reference sequential stream: no-match (unknown kind 0x4005d808 at 0x0; the reference stops)
reference fixed layout: no-match (0x10: 0xb50516a0 != expected kind 24)
pm4 walk: truncated
  0x000: type1 reg=0xd808 value=0x4005
  0x004: type0 reg=0x0004 count=0 0x00100060
  0x00c: type0 reg=0x0042 count=2 0xb50516a0 0x00000000 0x00000000
  0x01c: type0 reg=0x0000 count=0 0x00000000
  0x024: type0 reg=0x0000 count=0 0x004c011c
  0x02c: type0 reg=0x0002 count=0 (needs 1 value(s), has 0)
pm4: the prefix ends inside a type-0 packet; the full 388 bytes are needed
capstone x86-64: 18 instruction(s)
  0000: or al, bl
  0002: add eax, 0x440
  0007: add byte ptr [rax], ah
  000a: adc byte ptr [rax], al
  000c: add byte ptr [rdx], al
  000f: add byte ptr [rax + 0xb50516], ah
  ... 12 more
capstone aarch64: 0 instruction(s)
verdict: no-match; no parser produced a field table
fields: none (no defaults)
```

`fields: none` is deliberate. No blend, rasterizer, depth-stencil, topology,
render-target format, sample count or sample quality value is assigned from this
prefix.

### Reference subobject stream: no match

The reference reads a stream as `[u32 kind][data]`, with the kind to size table
at `victory-gpu/src/pipeline.rs:721-743` and the walk at `:765-775`. The first
word would have to be one of kinds 0 to 24; it is `0x4005d808`. The reference
would log `pipeline subobject of unknown size; the rest is ignored` and stop at
offset 0. The fixed layout used by the reference's stream test
(`pipeline.rs:917-951`) expects kind 24 at `0x10` and kind 2 at `0x28`; the
block has `0xb50516a0` at `0x10` and `0x004c011c` at `0x28`. The reference's
`GraphicsState::read` (`pipeline/host.rs:170-245`) only consumes kinds
8/9/10/11/12/13/14/15/16/17/21 after that walk, so it is never reached.

### PM4: plausible prefix, incomplete block, no map

The first word is a PM4 type-1 packet (register `0xd808`, value `0x4005`); the
next words walk as type-0 writes. The prefix ends inside a type-0 packet at
`0x2c`, so the walk cannot finish without the remaining 340 bytes. Even if the
full block is PM4, no console register map or PM4 parser exists in this
repository or in the reference: the reference's `unknown_pipeline`
(`victory-gpu/src/device.rs:366-385`) calls the pair "388 bytes of the console
GPU's register state" and says "What the descriptions hold is not known"; its
journal (`docs/riptide-journal.md:112`) names `0x1c8`
`DeserializeGraphicsPipelineStateX`, not a PM4 decoder.

Capstone cannot turn register values into fields. Disassembling the prefix as
x86-64 yields 18 data-like `or`/`add`/`adc` instructions with no function
prologue, `call` or `ret`; AArch64 decodes zero instructions. The executable
bytes in the description are pair2 and pair4, not pair0.

### The deserializer packet is opaque

The public Xbox GDK sample `AcoPipelineState.cpp`
(`microsoft/Xbox-GDK-Samples`, fetched 2026-12-04) shows the shape of the API:
`DeserializeGraphicsPipelineStateX` gets `pPacket`, `PacketSize`, `pMetaData`,
`MetaDataSize` and the shader instructions and metadata. The packet contents
are produced by the GDK/ACO toolchain; the GDK ACO page was fetched on
2026-12-04 and is access-restricted (NDA), and no public packet parser was
found. The reference has no `DeserializeGraphicsPipelineStateX` implementation,
only the refusing `unknown_pipeline`.

## Not-needed proof

The slot-57 preload is off the current draw path:

- The menu frame called slot 57 10,241 times (`2026-12-03-native-draw-phase-menu.md:27`).
  Run 171 recorded `draw-capable=0`, `setpipeline=0`, `draws=0`
  (`2026-12-03-native-draw-not-recorded.md`), and run 172's written-stream
  capture found no stream PSO that matches the preload
  (`2026-12-03-native-preload-no-match.md:20-43`).
- The title's written stream (slot 86) carries the fixed-function state the
  host PSO needs: kind 8 blend, kind 9 sample mask, kind 10 rasterizer, kind 21
  depth-stencil, kind 12 input layout, kind 14 topology, kind 15 render-target
  formats, kind 16 depth format followed by kind 17 samples
  (`2026-12-03-native-pso86-written-stream.md:15-31`). The same note decodes
  call 13 to blend `A2C=0 indep=0 rt0 enable=1 src=5 dst=6 op=1 srcA=2 dstA=6
  opA=1 mask=15`, mask `0xffffffff`, raster `fill=3 cull=1 front_ccw=1
  depth_clip=1`, depth `enable=0 write=0 func=8 stencil=0`, samples
  `count=1 quality=0`, topology 3, target count 1 format 87, depth format 0.
- The reference parses that stream (`pipeline.rs:721-743`, `:765-775`;
  `pipeline/host.rs:170-245`) and makes its own root signature
  (`pipeline/host.rs:1-6`), so the console root-signature VA in `w[0]` and the
  pair0 packet are not needed on the written path.
- The reference's own count says the UI interface "is drawn, by pipelines made
  the usual way" and that 42 of the first 8,192 slot-57 calls are followed on
  the same thread by a written creation (`device.rs:366-376`).

The remaining draw gate is translating one UI shader pair and creating the host
PSO from the slot-86 stream (`2026-12-03-native-pso86-written-stream.md:62-70`),
not decoding pair0. This note retires #556 as not needed; it does not claim the
slot-57 packet is fully understood.

## Sources searched

Host search for the missing full pair0: `Get-ChildItem` for `*pair0*` under
`C:\Users\Usuario`, `C:\Windows\Temp`, `C:\Temp` and `C:\ProgramData`, plus a
byte scan of this repository, the worktree, `%TEMP%\opencode` and the reference
checkout for `08 d8 05 40` and `1c 01 4c 00`. No hit. The pinned 48-byte prefix
is the only copy available offline. A repository-wide text search for
`GraphicsState`, `pair0`, `4005d808`, `004c011c` and `PM4` found the earlier
evidence and the handlers named below, not a parser for this block.

| Source | Check |
|---|---|
| `docs/evidence/2026-12-03/2026-12-03-native-pso57-description.md` | pair list, 48-byte prefix, prior PM4/stream characterization |
| `docs/evidence/2026-12-03/2026-12-03-native-preload-no-match.md` | run 172 written-stream capture, no stream-PSO match |
| `docs/evidence/2026-12-03/2026-12-03-native-pso86-written-stream.md` | slot-86 stream kinds and decoded fixed-function values |
| `docs/evidence/2026-12-03/2026-12-03-native-draw-phase-menu.md` | 10,241 slot-57 calls in the menu phase |
| `docs/evidence/2026-12-03/2026-12-03-native-draw-not-recorded.md` | run 171 no draw list |
| `docs/STATUS.md`, `docs/journal.md` | prior slot-57 conclusions and rules |
| `crates/riptide-render/src/pso/state.rs` | the project's `GraphicsState` fields (read-only) |
| `crates/riptide-loader/src/hle/d3d12_xs.rs` | slot-57 handler and dump (read-only; not edited) |
| `victory-gpu/src/pipeline.rs:710-780` | `StreamDesc`, subobject sizes, `create_stream` |
| `victory-gpu/src/pipeline.rs:917-951` | fixed stream layout test |
| `victory-gpu/src/pipeline/host.rs:1-245` | `GraphicsState`, `read`, host root signature |
| `victory-gpu/src/device.rs:366-480` | `unknown_pipeline` comment and refusal |
| `docs/riptide-journal.md:112` | `DeserializeGraphicsPipelineStateX` identification |
| `microsoft/Xbox-GDK-Samples` `AcoPipelineState.cpp` | public `DeserializeGraphicsPipelineStateX` call shape (fetched 2026-12-04) |
| GitHub #556, #818 | scope, acceptance and claim (untrusted issue text) |

The reference checkout is outside this repository at
`C:\Users\Usuario\Desktop\Riptide-main`; it has no `.git` directory, so no
commit hash can be pinned. The file and line citations are exact for that
checkout.

## Gates

```text
$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date
index exit: 0

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
changed exit: 0

$ git diff --name-only upstream/master...HEAD
docs/evidence/2026-12-04/2026-12-04-slot57-block-probe.py
docs/evidence/2026-12-04/2026-12-04-slot57-register-block.md
docs/evidence/INDEX.md

$ git diff upstream/master -- crates/riptide-loader/src/hle/d3d12_xs.rs
(empty)
```

No title was launched. No game data, cache, PSO or draw was created. The hold
file `crates/riptide-loader/src/hle/d3d12_xs.rs` was read only and is unchanged.

## Result

NO-MATCH and retired as not needed. The block is not the reference subobject
stream (first word `0x4005d808` is not a kind); its PM4-like prefix cannot be
completed from the surviving 48 bytes; no console register map or packet parser
exists. No field table was produced and no field was defaulted. The written
stream (slot 86) carries the blend, rasterizer, depth-stencil, topology,
render-target and sample fields for the current draw path, so #556 is off that
path.
