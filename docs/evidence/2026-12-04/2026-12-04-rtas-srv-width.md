command: pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict; pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
date: 2026-12-04
host: Windows 11 x64; PowerShell 7.6.2; no title launch; no GPU work
result: No dimension-11 console SRV record was found in the available reference sources or dumps; the 6-word width is not pinned and the plan row is marked dead.
title: Console RTAS SRV width search, no-hit and row retirement (#754, claim #808)

# Console RTAS SRV width search, no-hit and row retirement (#754, claim #808)

## Scope and verdict

Issue #754 asks for the console record width of SRV dimension 11
(`RAYTRACING_ACCELERATION_STRUCTURE`), or a complete no-hit search. The tree
currently copies 5 words (`host_view_width` and the matrix test both say 11 => 5).
`D3D12_RAYTRACING_ACCELERATION_STRUCTURE_SRV` holds one 64-bit `Location`, so
the PC union would make a 6-word map: format, dimension, component mapping,
padding, then the location low and high words. That 6-word map is only the PC
structure already documented in `docs/plans/console-view-descriptors.md`; it is
not a console record.

No dimension-11 SRV record was found in any available reference source,
descriptor-research ref, or dump. The 6-word width is therefore not pinned, the
loader is unchanged, and the RTAS row is retired as **dead** in the plan. No
guessed width or field map was introduced. `crates/riptide-loader/src/hle/d3d12_xs.rs`
was read only; the maintainer hold (#500) was respected.

The missing inputs, named:

- the pinned `public-v082 @ 70fb13b` tree is not present on this machine at the
  documented path `C:\Users\Nix\Desktop\VIctory-research\public-v082` or at the
  checked fallbacks;
- no slot-86 dump exists at `%TEMP%\opencode\pso86`, the path used by
  `docs/evidence/2026-12-03/2026-12-03-native-pso86-written-stream.md`;
- the one available replay capture records no RTAS views because its recorder
  nulls them before writing (see below).

## Sources searched

| Source | Pin or path | Result |
|---|---|---|
| Current base | `upstream/master` at `3f25178011ef6dab48748fbd994baaa8021d2b7e` | Only the existing 5-word code and the two UNKNOWN docs. No record. |
| Descriptor research | `origin/research/console-view-descriptors` | Same 5-word row and UNKNOWN note. No record. |
| Pinned evidence branch | `upstream/research/483-pso-gap` (local `6ef25ab`; journal pins its run records to `9a105d4`) | Same 5-word row and UNKNOWN note. No record. |
| Descriptor and dump branches | `test/757-descriptor-table-draw`, `fix/741-missing-cs-dumps`, `feat/reference-captures` | Same 5-word row. No dimension-11 dump. |
| Repository history | All 228 local and remote refs, `git grep` on the loader and descriptor docs | Widths `11 => 4` (older pre-padding branch `upstream/feat/52-int3-removal`) and `11 => 5` (all current refs). No `11 => 6`, no record. |
| Loader source | `crates/riptide-loader/src/hle/d3d12_xs.rs` at `upstream/master` | `host_view_width` dimension 11 is 5; the matrix test expects 5. No console record. Read only. |
| Pinned reference source | `public-v082 @ 70fb13b`, documented at `C:\Users\Nix\Desktop\VIctory-research\public-v082` | Missing on this machine; `Test-Path` false at the documented path and three checked fallbacks. |
| Available reference snapshot | `C:\Users\Usuario\Desktop\Riptide-main` (README base foxhound v0.8 `4349ab56`; no git metadata) | Host-side `create_srv` takes `[u32; 10]`; `view_address` reads RTAS words 4 and 5. No console record and no dump. File hashes below pin the content. |
| WSL reference worktrees | `/home/alt/proyectos/riptidePort/repo` at `34b4410`, `wt-1` at `5074a95`, `wt-25` at `a90fd81`, `wt-27` at `ada4981` | Same `view_address` read at words 4 and 5; same replay nulling of RTAS views. No record. |
| Replay capture | `C:\Users\Usuario\AppData\Local\Temp\rt-session\record\capture-1` from `wt-25` at `a90fd81` | 59 submissions, 355 lists, 42620 resources. The recorder nulls RTAS views before writing, so the capture cannot hold the record. A `--flow` read attempt exited -1; no record was extracted. |
| Slot-86 dump path | `%TEMP%\opencode\pso86` | Missing; `Test-Path` false. |
| Temp fixtures | `C:\Users\Usuario\AppData\Local\Temp\opencode` | No slot-86 stream, view-descriptor dump, or SRV record. Only small test fixtures. |
| Game directory logs | `C:\Users\Usuario\Desktop\GTA 6 PC` | No `D3D12-VIEW` record and no dump file. |

## What the reference source actually shows

The available reference snapshot has host-side handling for RTAS views, but it
does not define a console record width:

- `C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\descriptor.rs:1732`
  reads `create_srv(..., desc: *const [u32; 10], ...)`, a host-shaped 10-word
  description, not a 6-word console record.
- `C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\descriptor\host.rs:4709`
  reads the RTAS location from words 4 and 5 of that description. This is the
  PC union offset. It is an interpretation of a host description, not evidence
  that the console record ends at word 5.
- `C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\replay\snap.rs:1215-1226`
  detects an RTAS SRV and then writes a null slot with the note
  `views of acceleration structures are null in the capture`. The capture format
  therefore cannot be used to recover the console width.
- `C:\Users\Usuario\Desktop\Riptide-main\docs\fork-ray-tracing.md:16` records
  that the title does not use a ray-tracing API; its traversal reads title
  memory by address. That explains why no RTAS SRV record appeared in the
  capture and why none should be inferred from the PC structure.

The WSL reference worktrees show the same behavior at
`crates/victory-gpu/src/descriptor/host.rs:4942` and
`crates/victory-gpu/src/replay/snap.rs:1219`.

## Commands and outputs

Repository refs and the loader:

```powershell
git grep -n -i -E 'RAYTRACING_ACCELERATION_STRUCTURE|dimension 11|dimension-11|RTAS' upstream/master -- docs crates/riptide-loader/src/hle/d3d12_xs.rs
```

```text
crates/riptide-loader/src/hle/d3d12_xs.rs:10602:            11 => 5, // RAYTRACING_ACCELERATION_STRUCTURE
crates/riptide-loader/src/hle/d3d12_xs.rs:15602:            (11, 5), // RAYTRACING_ACCELERATION_STRUCTURE
docs/evidence/2026-12-04/2026-12-04-console-view-descriptors.md:27:- **SRV dimension 11 (raytracing acceleration structure) is UNKNOWN.**
docs/plans/console-view-descriptors.md:26:| 11 | RAYTRACING_ACCELERATION_STRUCTURE | 5 | GPUVA(2 expected) | **UNKNOWN** |
```

The same search on `origin/research/console-view-descriptors` and
`upstream/research/483-pso-gap` returns the same 5-word code and UNKNOWN note at
its own line numbers. The full-ref width scan returned only `11 => 4` on
`upstream/feat/52-int3-removal` (the older pre-padding model) and `11 => 5` on
the current refs. It returned no `11 => 6`.

A live log record would have shown a `D3D12-VIEW` line with dimension 11. None
exists:

```powershell
git grep -n -E 'd1=0xb|d1=11|d1=0xB' upstream/master -- docs
```

```text
(no output; git grep exit 1)
```

Dump paths and capture metadata:

```powershell
Test-Path 'C:\Users\Usuario\AppData\Local\Temp\opencode\pso86'
Test-Path 'C:\Users\Nix\Desktop\VIctory-research\public-v082'
Get-Content 'C:\Users\Usuario\AppData\Local\Temp\rt-session\record\capture-1\notes.txt'
```

```text
False
False
a resource died as the frame started: its contents may be missing
command list method Barrier is not recorded, and was called (74 times)
lists sent to a queue other than the drawing one are not in the capture (4138 times)
waits of the drawing queue (the swap chain makes some) are not replayed (2 times)
59 submissions, 355 lists, 42620 resources, 1577 pipelines; 7134 MB of the card's memory, 1108 MB of changes by the CPU; 12.8 s
```

Reference source excerpts:

```powershell
Get-Content 'C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\descriptor.rs' | Select-Object -Skip 1730 -First 10
Get-Content 'C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\descriptor\host.rs' | Select-Object -Skip 4705 -First 12
Get-Content 'C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\replay\snap.rs' | Select-Object -Skip 1212 -First 15
```

```text
pub(crate) extern "system" fn create_srv(
    _: This,
    resource: This,
    desc: *const [u32; 10],
    handle: u64,
) {
...
pub(crate) fn view_address(view: &View) -> Option<u64> {
    const STRUCTURE: u32 = D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE.0 as u32;
    match view {
        View::Shader(_, Some(desc)) if desc[1] == STRUCTURE => {
            Some(u64::from(desc[4]) | u64::from(desc[5]) << 32)
        }
...
fn resolved(r: &Recorder, mut s: Slot) -> Slot {
    let kind = i32::from_le_bytes([s.desc[4], s.desc[5], s.desc[6], s.desc[7]]);
    if s.kind == slot::SRV
        && s.described != 0
        && kind == D3D12_SRV_DIMENSION_RAYTRACING_ACCELERATION_STRUCTURE.0
    {
        r.problem("views of acceleration structures are null in the capture");
```

Pinned reference snapshot hashes:

```powershell
Get-FileHash 'C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\descriptor.rs','C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\descriptor\host.rs','C:\Users\Usuario\Desktop\Riptide-main\crates\victory-gpu\src\replay\snap.rs' -Algorithm SHA256
```

```text
77B21D00A2A01BF41E3EE13B3966FD4BE33917DD814AF8DD1D81CA890B437CDE  descriptor.rs
8DA311BF71B9E7BBD9AC410F75E809CF56D9BE8635FDE50DAACCD15E6862868B  descriptor\host.rs
DF3D3EE0E97C50812A8F163868BC32CBBC51378AE7CFC88EEB88F8AACE5A97DC  replay\snap.rs
```

WSL reference pin:

```bash
for r in repo wt-1 wt-25 wt-27; do git -C /home/alt/proyectos/riptidePort/$r rev-parse --short HEAD; done
```

```text
34b4410
5074a95
a90fd81
ada4981
```

## Decision

The search is complete for the inputs available on this machine. The RTAS row
is dead: no console record exists to pin a 6-word width, offset map, or test.
The code keeps its current 5-word behavior and remains blocked from a width
change until a real console record or a dimension-11 slot-86/view-descriptor
dump is supplied. The pinned `public-v082 @ 70fb13b` tree and a dimension-11
dump are the named missing inputs.

## Verification

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```
