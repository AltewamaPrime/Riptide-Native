command: static read of C:\Users\Nix\Desktop\VIctory-research\repos\foxhound-polish\crates\victory-gpu\src\replay (15 files), replay\record.rs, replay\play.rs, replay\snap.rs, replay\wire.rs, victory-formats\src\texture.rs, victory-gpu\src\{list.rs,texture.rs,tiles.rs,texback.rs,resource.rs}, victory-hle\src\modules\xg.rs, docs\replay.md, docs\architecture.md, public-v082\docs\{replay.md,riptide-rt-programme.md}; no game launched, no GPU work
date: 2026-12-02
host: Windows x64 (read-only source analysis)
result: The replay system records the translator's outbound host-D3D12 calls, not the title's console command stream; its frame file, memory snapshot/delta/restore and player are strong N4 reuse, but replay cannot prove N4's detiling acceptance and its explicit unrecorded-call list plus missing memory classes block a true zero-error gate; N5 needs a new live swapchain/queue path.

# Translator CAPTURE/REPLAY, command-stream recording and texture detiling

Scope: `victory-gpu`'s diagnostics replay and the texture-layout code it depends
on. Paths are relative to `C:\Users\Nix\Desktop\VIctory-research\repos\foxhound-polish`
unless absolute. Name collision: `victory-gpu/src/capture.rs` is the PNG screenshot
path (`capture.rs:1-5`), not frame replay; replay is `src/replay/`
(`replay/mod.rs:1-7`).

## 1. What exactly is recorded, and where the boundary is

**Recorded: the host layer's outbound D3D12 calls, at the host device vtable.**
The recorder is installed on the real `ID3D12Device` the translator created, before
anything is made with it (`host.rs:1120-1122`, `replay/record.rs:843-876`). It then
patches every host queue (`record.rs:1257-1275`) and command list (`record.rs:1277-1325`)
it sees. It records resource/heap/PSO/root-signature/descriptor creation, descriptor
writes, closed list commands, direct-queue submissions, and the presented texture
(`record.rs:943-1018`, `1032-1183`, `1913-1927`; `wire.rs:559-579`).

**Not recorded: the title's D3D12.X calls or console GPU packets.** The title's
inlined command writer is deliberately prevented from building packets: the list's
put pointer and all four limits are zero, so every inline check fails and every
command reaches a vtable method (`list.rs:3-6`, `list.rs:99-116`; the test at
`list.rs:2479-2496` asserts `put >= draw_limit && put >= api_limit`). What the
recorder sees is therefore the *post-translation* D3D12 call, after the translator
resolved resources, views, root arguments, shader and pipeline state. `wire::Cmd`
is a D3D12-level IR (`wire.rs:340-377`), not a console packet format.

**Boundary details.** Only `D3D12_COMMAND_LIST_TYPE_DIRECT` submissions are captured;
other queues are noted and skipped (`record.rs:1913-1927`, `snap.rs:76-83`). It captures
host D3D12 resource memory, not title/console memory; no code reads the title's command
ring or PM4 bytes. `present.bin` is the host back buffer (`host.rs:11725-11740`). A
capture is a record of *the translator's decisions for one frame*, not a reconstruction
of what the title submitted.

## 2. How replay restores memory and resubmits work

**Capture side (restore set).** At the frame's first submission the card is drained
and every live, non-late device-local resource (`Seen::No`) is snapshotted except back
buffers and aliased "idle" resources (`snap.rs:390-429`, `475-482`; `gpu.rs:322-348`).
Buffers are copied in pieces of at most 32 MiB; textures are copied per subresource
when the whole texture exceeds the 256 MiB staging limit (`snap.rs:482-530`). The start
state of every texture is taken from the barriers seen (`snap.rs:425-429`,
`states.rs:1-16`). The capture is written as `contents.bin`; zero pages are stored as a
sentinel (`snap.rs:584-600`, `wire.rs:536-551`). CPU-visible texture contents are not
kept (`docs/replay.md:149-152`).

**Per-submission CPU changes.** Before each submission, the recorder compares 4 KiB
pages of every buffer the submission reads (all of a buffer a descriptor names) with
what it kept last time, and writes the changed runs to `deltas.bin` (`snap.rs:707-814`).
Each submission stores its `Delta` list plus the descriptor slots written since the
previous submission (`snap.rs:816-897`; `wire.rs:516-530`). This is the entire
"CPU wrote memory both sides see" channel.

**Replay side.** The player makes its own D3D12 device on the recorded adapter (or a
forced vendor), not through the translator (`play.rs:3528-3581`). It recreates heaps
and resources (`play.rs:735-824`), root signatures/command signatures/query heaps and
pipelines from recorded parts and shader blobs (`play.rs:932-1036`), descriptor heaps
(`play.rs:1177+`), uploads `contents.bin` through a staging buffer
(`play.rs:1508-1640`), and then submits the recorded lists (`play.rs:3118-3171`).

**Restore set on replay.** `make_masters` creates copy-source "master" copies only of
resources the frame writes: transitions into write states, copy destinations, resolves,
UAV root views, `WriteImmediate`, and buffers named by UAV descriptors, plus resources
named by CPU deltas (`play.rs:1772-1909`). Idle aliases, back buffers and read-back
resources are excluded (`play.rs:1894-1909`). Before every loop, `restore` transitions
those resources to `COPY_DEST`, copies the masters back, restores their start states,
and also restores the merge bases (`play.rs:2045-2093`). `--no-restore` turns both the
masters and the restore off (`docs/replay.md:81`).

**What is merged.** Copies of CPU-written memory do not overwrite words the card wrote
in this run, because atomics make the card's results differ per run; the merge pass
compares the recorded value, the current value and the base value and leaves card-written
words alone (`play/merge.rs:1-17`, `59-100`; `play.rs:2357-2389`). `--no-merge` applies
the recorded copies verbatim (`docs/replay.md:124`). The report counts the merges.

**What can differ between runs.**
- Atomics and the order places are given out (the title's culling), so indirect lists
  and everything pointing into them differ (`docs/replay.md:116-124`).
- Missing other-queue work and lists that were not recorded (`snap.rs:76-83`,
  `play.rs:680-692`).
- Aliasing: an overlapping resource is treated as without contents; only the aliasing
  barrier is tracked (`docs/replay.md:151-152`, `states.rs:1-10`).
- View replacements get a private heap per submission (64 MB for two million views);
  upload heaps become custom write-combined heaps (`docs/replay.md:156-159`).
- Resource flags are dropped, including `0x800` (not resident); readiness/residency is
  not replayed (`play.rs:767-771`).
- The adapter may be another vendor; root signatures or pipelines can be refused
  (`play.rs:944-947`, `3528-3581`).
- Card clocks are the system's, so timing changes even when bytes match
  (`docs/replay.md:164-165`).

## 3. Is the title's console GPU command stream decoded today?

**No.** There is no command processor, PM4/type-3 packet decoder, or ring-buffer
reader in the workspace. The layer only sees D3D12 API calls, and in fact only the
calls the *translator* makes on the host.

Entry points and what they are:
- Host command-list methods: `record.rs:1032-1183` (wire `Cmd`), replay
  `play.rs:2688-3070`. `Cmd` variants are draws, dispatches, copies, resolves,
  barriers, root arguments, descriptors, clears, queries and `ExecuteIndirect`
  (`wire.rs:340-377`).
- The title's inline packet path is disabled, not decoded (`list.rs:3-6`,
  `99-116`, `2479-2496`).
- `VICTORY_THIN=1` records *host list calls* into a word stream and replays them on
  worker threads. It is an internal serialization of translator calls, not a console
  packet format (`list/thin.rs:1-30`, `186-223`, `866-1085`; `CHUNK = 1024` at
  `thin.rs:33`).
- `indirect.rs` parses only D3D12 indirect argument records (draw/dispatch tuples),
  not a command stream (`indirect.rs:1-25`; "dispatch packets" at `indirect.rs:274-278`).
- `xg.rs` is a title-callable texture-layout library, not a stream decoder
  (`victory-hle/src/modules/xg.rs:1-9`).

So the README's "decode the console command stream" is **new work** for Riptide
Native. The translator's capture cannot be used as a decoded console stream; at best
it is a reference of what the translator emitted for one frame.

## 4. Xbox texture tiling/detiling

**Core is pure and table-driven.** `victory-formats/src/texture.rs` implements the
GFX10.3 (RDNA2) addrlib layout: swizzle modes by hardware number
(`texture.rs:35-86`), layout validation (`324-350`), block dimensions
(`391-409`), mip-tail placement, `detile`/`tile` (`691-718`) and the run-copy
inner loop (`730-830`). Micro-tile patterns are tables (`MICRO` at `230-295`,
`shared_pattern` at `300-308`), not per-format code.

**Format coverage.** `format(dxgi)` maps DXGI number ranges to element bytes,
block-compressed 4x4, and a stencil-plane flag (`texture.rs:881-914`). It covers
1/2/4/8/12/16-byte elements and BC formats; it explicitly returns `None` for 96-bit,
1-bit, packed 4:2:2 and video formats (`texture.rs:891-895`). Depth+stencil is split
into two planes (`texture.rs:942-1000`). Compression metadata planes (HTILE, CMASK,
FMASK, DCC) are deliberately omitted (`texture.rs:942-949`).

**Where the paths are.**
- GPU upload of title-written streamed textures: `victory-gpu/src/texture.rs:1-20`
  (detile whole texture on change, plane 0 only), `1808-1855` (the detile call).
- CPU reads of GPU-written textures: `texback.rs:1-25` retiles the texels into title
  memory in console layout; `texback.rs:234` calls `Layout::tile`.
- Resource sizing: `resource.rs:129-147` is a fallback format table; `149-184` builds
  the console layout; `186-205` sizes the resource. The `R32_FLOAT`, 256x256,
  `SW_64KB_R_X` ocean case configures Series S/X pipes (`resource.rs:3655-3675`).
- Title-facing `xg_xs.dll`: layout method, copies in/out, 64 KiB tiling
  (`victory-hle/src/modules/xg.rs:1-9`, `292-330`, `375-406`, `408-440`, `461-540`).

**Limits that matter.** The layout only addresses linear modes, non-XOR modes and the
one configured R32 plane; other `_X`/`_T` XOR modes and MSAA need pipe/bank facts
(`texture.rs:587-598`). 3D textures accept only a subset of swizzles, and MSAA is
only 2D, one mip, non-linear (`texture.rs:328-341`). There is a golden XCL-derived
reference test for the water XOR layout (`texture.rs:1009-1045`), plus round-trip
tile/detile tests, but no replay-level detiling test.

**Do not confuse `tiles.rs`.** It is D3D12 reserved-resource "levels on demand"
(`tiles.rs:1-30`, `CreateReservedResource` at `tiles.rs:995`), not console tiling.

## 5. Reuse table for a native renderer that owns the D3D12 device

| component | file:line | reusable for | coupling / risk |
|---|---|---|---|
| `wire` frame model | `replay/wire.rs:340-377`, `516-579` | N4 canonical frame IR and file format (resources, PSO parts, lists, deltas, contents, present) | D3D12-specific, version 1, no console addresses; little-endian, same-machine only (`wire.rs:1-8`) |
| frame memory snapshot | `replay/snap.rs:390-531`, `707-814` | N4 "what memory does this frame need" and deterministic replay | host D3D12 resources only; excludes MSAA, CPU-visible textures, >256 MB levels, other queues |
| texture states | `replay/states.rs:1-80` | barrier-derived state tracking for restore | trusts barriers seen; enhanced barriers are not recorded |
| player core | `replay/play.rs:735-1036`, `3528-3581` | N4 offline renderer: own device, heaps, resources, PSOs, descriptors, submit loop | uses recorded host blobs and translator descriptor layout; no swapchain |
| restore/merge | `replay/play.rs:1772-2093`; `play/merge.rs:59-100` | repeated deterministic loops; card/CPU write merge | masters roughly double written-resource VRAM; merge assumes atomics nondeterminism |
| capture hook | `replay/record.rs:843-876`, `1006-1325` | capture from a translator run only | patches host vtables per object; assumes translator device/queue/list model; skips its own calls via `Ours` (`record.rs:376-403`) |
| experiment/diff tools | `replay/edit.rs`; `play/diverge.rs`, `play/pixel.rs` | N4 debugging: skip passes, barrier experiments, first divergent command, pixel history | all D3D12-level; `--retranslate` depends on `victory-shader` |
| texture layout + detile | `victory-formats/src/texture.rs:35-86`, `691-718` | N4 detiling acceptance test and asset interpretation | GFX10.3-only; no metadata planes; XOR/MSAA gaps |
| streamed-texture upload | `victory-gpu/src/texture.rs:1-20`, `1808-1855` | algorithm for N4 texture upload/detile | coupled to translator watch, staging pool and host-copy model; whole-texture detile |
| `xg` HLE | `victory-hle/src/modules/xg.rs:292-540` | title-facing layout API while the title still runs under our loader | 15-mip out struct limit; not needed once no title code calls it |
| live present/swapchain | `host.rs:11725-11749` | N5 reference for present, tearing, Streamline hooks | translator runtime path; replay itself has no swapchain |
| PNG frame capture | `capture.rs:1-5` | screenshots only | not replay, not deterministic |

**Portability verdict.** The pure `victory-formats` layout code, the `wire` model,
snapshot/delta capture and the player's object/pipeline creation are portable. The
recorder is translator-coupled: it assumes a host device created by `victory-gpu`,
per-object vtable shims, the translator's descriptor slot model, resource names such
as `"on the card"`, and its residency flags. A native renderer should emit the wire
model from its own recording layer instead of hooking itself.

## 6. Known replay limits versus N4's zero-error acceptance

The recorder has an explicit "called but not recorded" list. Any hit increments a
counter and becomes a capture note (`record.rs:1221-1243`, `snap.rs:1039-1043`), so it
is visible but not replayable: reserved/tiled resources, bundles (`ExecuteBundle`),
`CopyTiles`, `ClearState`, stream output, `ClearUnorderedAccessView`, predication,
atomic copies, sample positions, render passes, meta commands, ray tracing,
`SetPipelineState1`/`DispatchRays`, shading rate, enhanced barriers, stencil-ref
variants, depth bias, `SetProgram`, `DispatchGraph` (`record.rs:987-1002`,
`1011-1017`, `1186-1217`). Enhanced barriers are actually emitted by the host
placement path when the device supports them (`host/place.rs:130-187`), and are not
recorded.

Memory and state limits:
- MSAA texture contents, CPU-visible texture contents and texture levels over 256 MB
  are not kept; other-queue work is not kept (`snap.rs:497-530`; `docs/replay.md:149-152`).
- Aliased resources that overlap the one last used are treated as empty
  (`docs/replay.md:151-152`).
- Addresses inside indirect arguments (vertex buffers, root views) are not rewritten
  and are reported as wrong; unknown root views become null (`docs/replay.md:153-155`;
  `play.rs:680-715`).
- Views replaced during the frame get a per-submission heap (64 MB per two million
  views); upload heaps change type and resource flags including non-resident are
  dropped, with residency not replayed (`docs/replay.md:156-159`, `play.rs:767-771`).
- CPU deltas include pages the card wrote; those are merged rather than replayed
  (`docs/replay.md:160-163`, `play/merge.rs:1-17`).
- Capture is expensive and time-limited: 9 GB and ~5.4 s in a synthetic frame; a real
  frame may be capped at 20 s by default (`docs/replay.md:34-46`).
- A capture with the RT builder on hangs in replay because the host ready/land contract
  is not replayed (`public-v082/docs/riptide-rt-programme.md:83-97`).

N4 acceptance gaps, specifically:
- **Zero debug-layer errors/warnings is not tested by the replay tool.** The debug layer
  is optional (`play.rs:3531-3544`), the report only lists messages (`docs/replay.md:85`),
  and there is no pass/fail threshold. The image match is only against the recorded
  present, via PSNR/hash (`play.rs:3320-3370`), not proof the frame is valid.
- **Detiling is not exercised by replay at all.** `contents.bin` is host-layout
  `GetCopyableFootprints` data (`wire.rs:536-547`, `snap.rs:475-531`), so a replay can
  be byte-perfect without ever running a `Layout::detile`.
- **The command stream in the capture is the translator's output**, not the title's
  console stream. N4's "captured frame's command stream" is only satisfied in the
  post-translation sense; proving the native console-stream path needs a different
  capture (N2's ring heap) and a new decoder.
- **`notes.txt` is never empty by design**: totals, drawing-queue waits and other-queue
  relay copies are expected (`docs/replay.md:30-32`). A zero-error gate needs an
  explicit allow-list, not an empty file.

## What is UNVERIFIED

- Whether a GTA VI frame calls any not-recorded method, or uses enhanced barriers,
  reserved/tiled resources, render passes, clear-UAV, bundles or stream output. No
  `notes.txt` from a GTA VI capture was read and no census was run.
- Whether current captures replay with zero D3D12 debug-layer errors and a matching
  image. No replay was executed here.
- Whether detiling coverage handles every GTA VI texture: BC7/BC5, depth, MSAA, XOR
  render/depth targets and metadata planes are code-read only, not enumerated from a
  capture.
- Whether a translator host-D3D12 capture is an acceptable N4 frame representation, or
  whether N4 requires true console packet decode. Provenance is clear; sufficiency is
  not tested. The exact relation between the title's ring heap (N2) and the captured
  host lists is also unread; no code reads title command memory.
- Whether `VICTORY_THIN`'s word stream is stable enough to be an interchange format;
  it is internal and has no version.
- Whether replay works across machines/adapters. The player handles root/PSO refusal
  (`play.rs:944-947`), but no cross-machine run was made.
- Whether `public-v082` and `foxhound-polish` are the same revision. `docs/replay.md`
  is byte-identical; other docs differ, so treat public-v082 as a snapshot, not proof
  of the source tree read here.
