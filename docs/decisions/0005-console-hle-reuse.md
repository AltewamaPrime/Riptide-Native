# 0005: Console HLE reuse: keep the behavior, replace the host path

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Supersedes: -

## Context

The seven "ours" DLLs in the loader report are already implemented in the
translator: `xmem.dll`, `d3d12_xs.dll`, `xg_xs.dll`, `xapu.dll`, `AcpHal.dll`,
`chad.dll`, `XCRDAPI.dll`. Their behavior is evidence, including the bugs that were
found and fixed. The code is GPL-3.0-or-later and may be reused with attribution, but
it is not a drop-in: parts of it encode the translator's copy model, host descriptor
tables and per-call translation, which are the things this project replaces.

The reference modules and the title's actual import counts:

| DLL | reference module | imports | what it does |
|---|---|---:|---|
| `xmem.dll` | `victory-hle/src/modules/xmem.rs` | 12 | console memory: pages, physical pages, mappings, working set |
| `d3d12_xs.dll` | `d3d12x.rs` + `victory-gpu/device.rs` | 3 | virtual-memory config, device creation, root-signature serialization |
| `xg_xs.dll` | `xg.rs` + `victory-formats/texture.rs` | 2 | texture-layout computer, swizzle suggestions, tiling/detiling |
| `xapu.dll` | `apu.rs` | 5 | Opus decode queue |
| `AcpHal.dll` | `audio.rs` | 9 | APU heap, SHAPE contexts, XMA decode, WASAPI output |
| `chad.dll` | `dsp.rs` | 5 | audio DSP convolutions |
| `XCRDAPI.dll` | `dstorage.rs` | 1 | DirectStorage factory, queues, BCPack/zlib decompression |

Evidence for the counts: `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md`.
Module heads and exports: the line ranges below.

## Decision

**Port the modules, keep the behavior, replace the host path.** Each port is a
deliberate copy-and-adapt with file-level attribution in `NOTICE`; no blind
copy-paste. The ABI, error codes, structures and tests travel. Anything that exists
because the translator mirrors memory, rebuilds descriptors per draw, or hooks the
host device is re-done or deleted.

| DLL | keep | redo / deliberately differ | known gaps to keep visible |
|---|---|---|---|
| `xmem.dll` | ABI names/signatures, 64 KiB pages, 4 KiB page numbers, hooks, placeholder/run/alias semantics (`xmem.rs:1-4`, `:2781-2810`; ADR 0002) | the allocator policy and the 40-bit page table are ours; no copy/mirror model; no translator page cache | no decommit export; host section/placeholder workarounds; 2^37 shader-directory ceiling (`xmem.rs:79-82`, `:298-312`) |
| `d3d12_xs.dll` | `D3D12ConfigureVirtualMemoryX`, `D3D12XboxCreateDevice`, root-signature serialization, the feature/option answers (`d3d12x.rs:1-3`, `:14-22`, `:83-110`; `device.rs:183-213`) | the device, renderer, command execution and descriptor model are new; `D3D12ConfigureVirtualMemoryX` must return the range `riptide-mem` owns, not host user space | feature values are an RDNA2 approximation; device creation is a bridge to our renderer |
| `xg_xs.dll` | table-driven GFX10.3 layout, swizzle modes, tile/detile (`xg.rs:1-10`, `:602-607`; `victory-formats/src/texture.rs:3-16`) | upload/detile ownership and the resource path belong to `riptide-render`; no translator watch/copy path | XOR/MSAA and metadata planes (HTILE/CMASK/FMASK/DCC) are not covered; `:369`, `:485` return `E_NOTIMPL` |
| `xapu.dll` | Opus decode, one-result-per-command queue, error codes (`apu.rs:1-10`, `:146`, `:409-413`) | host thread/queue policy may change; only plain Opus decode is implemented | rate conversion / decode-convert returns `E_NOTIMPL` (`apu.rs:163-169`) |
| `AcpHal.dll` | APU heap, SHAPE contexts, XMA decode, WASAPI output (`audio.rs:1-18`, `:939-947`) | host audio device ownership; no translator capture path | SHAPE rate conversion/EQ/filters/mixing are not emulated (`audio.rs:6-10`, `:873`); APU size limits not enforced (`:140-141`) |
| `chad.dll` | mono 1024-frame convolution, stream/ticket protocol (`dsp.rs:1-18`, `:275-279`) | host thread policy may change | stereo and 512-frame convolutions and other transforms output zeros (`dsp.rs:16-18`); hardware gain unknown (`:37`) |
| `XCRDAPI.dll` | factory, queues, BCPack/zlib, ordered completion (`dstorage.rs:1-22`, `:1781-1783`) | page/physical-page access uses `riptide-mem`, not the translator mirror; worker policy may change | unknown interface slots log and fail; unsupported options return `E_NOTIMPL` (`:1416`, `:1513`, `:1517`) |

`GameInput.dll` is the eighth "ours" surface even though the report classifies it as
host by name: the title imports ordinal `#1`, which is `GameInputCreate`; the
translator implements it (`gameinput.rs:765`, `:1297-1304`). Port it for input; ADR
0006 covers the ordinal.

## Porting rules

1. Copy the module and its tests, add `NOTICE` attribution and a module line saying
   "ported from … at commit …".
2. Keep the reference tests; add one test that exercises the native path the
   translator did not have (for example, an xmem run against `riptide-mem`, or an xg
   detile against the native upload).
3. Keep every shortcut comment and known gap in the ported file; a silent fix is a
   behavior change without evidence.
4. Remove or gate translator switches (`VICTORY_*`) rather than carrying them into the
   new default.
5. Do not port the translator's copy/mirror path, per-draw descriptor tables, or host
   device interception. If a module needs one, that is a design issue for an ADR, not
   a copy.

## Order

Boot needs `xmem`, `d3d12_xs`, and `xg_xs` first. World needs `XCRDAPI`. Audio
(`xapu`, `AcpHal`, `chad`) and input (`GameInput`) can follow once the loader and the
device exist; their absence must be visible in the first live failure list, not
silently stubbed.

## Evidence

- Module heads/exports and gaps: `victory-hle/src/modules/{apu,audio,dsp,dstorage,gameinput,xg}.rs`,
  `d3d12x.rs`, `xmem.rs`; `victory-gpu/src/device.rs:183-213`;
  `victory-formats/src/texture.rs:3-16`.
- Import counts: `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md`.
- ABI split: ADR 0002.
- Ordinals and title DLLs: ADR 0006.
