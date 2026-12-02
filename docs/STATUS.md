# Status

The scoreboard. Every line has evidence: a commit hash, a log path with its command,
or a primary source. If it has none, it is not done.

Last updated: 2026-12-02.

## Milestone: N0 is complete

Run 13 is the milestone: **the title created its own host `ID3D12Device` and a real
direct `ID3D12CommandQueue`** (`docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`).
A stranger can verify it from the log lines `D3D12-DEVICE mode=real host=...` and
`D3D12-QUEUE created ... kind=0 (DIRECT)`, and from the assert moving off `+0x19f4f58`
to `+0x2478826`, which is the next device call, not the device creation. Under the rule
"the loader is done when the title creates its own device and queue", N0 ends here;
everything after this is the renderer.

## Done

| item | evidence |
|---|---|
| Repository, licence, contribution and evidence rules | `e124014`; `README.md`, `CONTRIBUTING.md`, `LICENSE` |
| Reference documents read and summarised | `e124014`; `docs/journal.md` entry 2026-12-02 |
| Reuse/rewrite decision (ADR 0001) | `e124014`; `docs/decisions/0001-reuse-or-rewrite.md`; N4 non-dependency constraint added 2026-12-02 |
| Translator machinery map: loader/memory | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-translator-loader-memory.md` |
| Translator machinery map: replay/detiling | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md` |
| Translator machinery map: shader/AOT | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-translator-shader-compile.md` |
| N1.1: page-directory and header reader (`riptide-dump`) | `aaacf87`; `docs/evidence/2026-12-02/2026-12-02-page-directory-verify.md` |
| Dump map and gate scan independently reproduced | `aaacf87`; 36,025/36,025 pages; 2,682 headers; marks 4/251/1,395/762/270 |
| Import/export census of the user-supplied exe | `docs/evidence/2026-12-02/2026-12-02-exe-import-census.md`; `tools/pe_census.py` |
| ADR 0002: page table and XMem ABI split | `docs/decisions/0002-memory-page-table-and-xmem-abi.md` |
| ADR 0003: ring heap contract from the XMem trace (2,259.1 MiB virtual / 6,345 physical pages) | `docs/decisions/0003-ring-heap-evidence-gate.md`; `docs/evidence/2026-12-02/2026-12-02-xmem-trace-analysis.md` |
| ADR 0004: no copy-based fallback; N2 is core | `docs/decisions/0004-no-copy-fallback.md` |
| N1.2: device-free page table (`riptide-mem`) | `8705af9`; `docs/evidence/2026-12-02/2026-12-02-riptide-mem-tests.md`; 3 unit + 17 integration + 1 doc test; clippy clean |
| XMem trace analysed (`xmem-boot.jsonl`) | `docs/evidence/2026-12-02/2026-12-02-xmem-trace-analysis.md`; `tools/analyze_xmem_trace.py` |
| ADR 0003 corrections: sorted-order warning, one placement at frame 89, temporal question parked | `docs/decisions/0003-ring-heap-evidence-gate.md` |
| N0.1: PE32+ parser (`riptide-pe`) | `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md`; 20 unit + 1 opt-in title test; clippy clean; ported from `victory-pe` with `NOTICE` |
| Loader report 0: parse (not bind) | `docs/evidence/2026-12-02/2026-12-02-loader-report-0.md`; 68 modules, 587 symbols, 10 sections, 1 export, 2 TLS callbacks, 24 ordinal imports |
| ADR 0005: console HLE reuse (keep/redo/differ for the 7 DLLs) | `docs/decisions/0005-console-hle-reuse.md` |
| ADR 0006: ordinals from the loaded module; title DLLs as modules | `docs/decisions/0006-import-resolution.md`; `docs/evidence/2026-12-02/2026-12-02-hle-ordinals.md`; `tools/pe_exports.py` |
| Signature claims for HLE routes | `crates/riptide-loader/src/bind.rs`; 5 claims; 5 tests |
| Socket ordinal policy: `accept` loud failure; 23-row route table | `docs/decisions/0006-import-resolution.md`; `BindRecord::stub` |
| ADR 0007: Whiplash comparison (D3D12, low-memory profile, wave modes) | `docs/decisions/0007-whiplash-comparison.md`; PLAN rules; named 8 GB hardware evidence requirement |
| Binding plan: `Resolver`/`Resolution`/`BindReport`, first failure | `crates/riptide-loader/src/plan.rs`; 2 tests; loader total 10 tests |
| `accept` caller logging requirement | `docs/decisions/0006-import-resolution.md`; `docs/BOOT_REPORT.md` |
| Windows loader path: map, bind, TLS, entry | `crates/riptide-loader/src/{win,tls,thunks,resolve,boot}.rs`; `examples/run.rs`; loader tests; bind-only runs plus live entry runs 1-29 |
| Bind-only run (no entry, no title code) | `docs/evidence/2026-12-02/2026-12-02-loader-bind-only.md`; first run 1 HLE / 476 host / 72 title / 38 missing; TLS index 2, 53,246 loads patched |
| `xmem` HLE layer over `riptide_mem` | `crates/riptide-loader/src/hle/xmem.rs`; 13 exports, claims in `src/bind.rs`; `docs/evidence/2026-12-02/2026-12-02-missing-classification.md` |
| Latest bind-only | `docs/evidence/2026-12-02/2026-12-02-loader-live-29.md`; 31 HLE / 463 host / 72 title / **21 missing**; all title DLLs at 0 missing; first missing `chad.dll!XDspActivate` |
| `D3D12SerializeVersionedRootSignature` host alias (with claim) | `src/boot.rs` `HOST_ALIASES`; `src/bind.rs` claim; same evidence file |
| Missing-import classification (25 implementable, none stubbed) | `docs/evidence/2026-12-02/2026-12-02-missing-classification.md` |
| Live entry run 1 (traps) | `docs/evidence/2026-12-02/2026-12-02-loader-live-1.md`; only missing call `d3d12_xs!D3D12ConfigureVirtualMemoryX` from `game_scarlett_master.exe+0x1e1cfe5`; returned `E_NOTIMPL`; title hit `STATUS_BREAKPOINT` at `+0x1e1cfe9` |
| `D3D12ConfigureVirtualMemoryX` HLE | `src/hle/d3d12_xs.rs`; validates, fills host user-space range, `S_OK`; claim in `src/bind.rs`; missing 25 -> 24 |
| Live entry run 2 | `docs/evidence/2026-12-02/2026-12-02-loader-live-2.md`; virtual-memory config `S_OK`; `LoadLibraryExW("xgameruntime.dll")` returned null; title asserted at `game_scarlett_master.exe+0x5a91c21` (`STATUS_BREAKPOINT`) |
| Kernel-loader HLE + `xgameruntime` pseudo module | `src/hle/kernel.rs`, `src/hle/xgameruntime.rs`; console names get pseudo handles; unresolved dynamic exports log `MISSING-EXPORT` and return null |
| Live entry run 3 | `docs/evidence/2026-12-02/2026-12-02-loader-live-3.md`; six `xgameruntime` exports resolved in one block, all null, same assert at `+0x5a91c21` |
| Six runtime initialisation exports | `src/hle/xgameruntime.rs`; `InitializeApiImpl*` return `S_OK`, `XErrorReport` logs, `QueryApiImpl` logs `MISSING-QAPI` and returns `NOT_SUPPORTED`; six claims |
| ADR 0008: dynamic console dependencies | `docs/decisions/0008-dynamic-console-dependencies.md`; census is a lower bound; stable pseudo handles; named null exports |
| Live entry run 4 | `docs/evidence/2026-12-02/2026-12-02-loader-live-4.md`; six exports real, five `MISSING-QAPI` pairs, `GameInputCreate` called, new assert at `+0x5925915` |
| `GameInputCreate` HLE object | `src/hle/gameinput.rs`; real COM object and timestamp; every input method logs `MISSING-GAMEINPUT` and fails; ADR 0009 |
| Canonical launcher + runner-hash guard | `tools/run-bounded.ps1`; rebuilds first, hashes, refuses mismatch before lock and before launch, passes `--runner-hash` into `loader-report.txt` |
| Run 5 attempt 1 | `docs/evidence/2026-12-02/2026-12-02-loader-run5-blocked.md`; lock file present but not held; under 45-minute rule, not removed; no title launched |
| Live entry run 5 | `docs/evidence/2026-12-02/2026-12-02-loader-live-5.md`; runner hash recorded; first input method `RegisterDeviceCallback` tolerated; `DStorageGetFactory` fatal; new assert at `+0x1d8e505` |
| Storage factory HLE object | `src/hle/dstorage.rs`; real COM factory, working `IUnknown` and `SetStagingBufferSize`, named `MISSING-DSTORAGE` failures; ADR 0010 |
| Run 6 attempt 1 | `docs/evidence/2026-12-02/2026-12-02-loader-run6-blocked.md`; active `victory-rtcache.exe run ... --execute` holds the lock; no title launched |
| ADR 0010 storage scoping | `docs/decisions/0010-storage-factory-boot-instrument.md`; OpenFile/CreateQueue makes storage its own milestone; otherwise factory suffices |
| Live entry run 6 | `docs/evidence/2026-12-02/2026-12-02-loader-live-6.md`; storage factory accepted, no storage method named; new assert at `+0x2237178` in a graphics/feature path |
| Breakpoint-context VEH | `examples/run.rs`; logs `BREAKPOINT rip`, `rsi` owner, a safe 0x40-byte dump with `+0xc`, vtable owner, and 12 caller frames before the title's own handler runs |
| Live entry run 7 | `docs/evidence/2026-12-02/2026-12-02-loader-live-7.md`; `rsi` is title private heap, not an HLE object; `[rsi]=0`, `+0xc=0`; lookup is a virtual path resolver for `D:\LocalDumps`; QAPI hypothesis rejected |
| Launcher stderr fix | `tools/run-bounded.ps1`; cargo stderr no longer terminates the launcher under `$ErrorActionPreference='Stop'`; build exit checked explicitly |
| ADR 0011 + fixed mounts | `docs/decisions/0011-fixed-mounts.md`; `src/mounts.rs` maps `G:` to the title folder and `T:` to `<cache>/temp` with `DefineDosDeviceW`, probes both, hard-errors on failure; ADR 0010 records the rejected QAPI hypothesis |
| Live entry run 8 | `docs/evidence/2026-12-02/2026-12-02-loader-live-8.md`; G:/T: mounted; assert stayed at `+0x2237178`; `DStorage OpenFile` and a sixth QAPI pair appeared |
| Storage milestone opened | `docs/decisions/0010-storage-factory-boot-instrument.md`; `OpenFile` named in run 8, so DirectStorage/BCPack is its own milestone; no file or completion faked |
| Path scan expanded | `examples/run.rs`; VEH scans stack, registers and key buffers for UTF-16 and ASCII path-like strings |
| Live entry run 9 | `docs/evidence/2026-12-02/2026-12-02-loader-live-9.md`; path recovered: `appdata0.rpf` under `D:\LocalDumps`; G:/T: mounts do not populate the cache; sixth QAPI pair `b884675d` |
| Mount cleanup fix | `src/mounts.rs` removal now uses `DDD_REMOVE_DEFINITION | DDD_RAW_TARGET_PATH`; `Mounts` drop guard; launcher removes G:/T: in `finally`; `subst` empty after tests |
| Path-API logging | `src/hle/files.rs`; `CreateFileW`, `GetFileAttributesW/ExW`, `FindFirstFileW`, `CreateDirectoryW`, `DeleteFileW`, `MoveFileExW` log the first path per API with caller and forward to host; bind-only 30 HLE / 463 host |
| Live entry run 10 | `docs/evidence/2026-12-02/2026-12-02-loader-live-10.md`; `GetFileAttributesW("G:\\appdata0.rpf")` succeeds; `OpenFile` fails; `D:\LocalDumps` is the crash fallback; `subst` empty after run |
| `DStorage OpenFile` implementation | `src/hle/dstorage.rs`; real host file object, real `IUnknown`/`Release`, named file-method failures; no queue/read faked |
| Live entry run 11 | `docs/evidence/2026-12-02/2026-12-02-loader-live-11.md`; OpenFile works; RPFs opened via `CreateFileW`; `D3D12XboxCreateDevice` fails; new assert `+0x19f4f58`; new QAPI pairs incl. storage `f4faf4d4�` |
| Device boot instrument (ADR 0012) | `src/hle/d3d12_xs.rs`; 160-slot table, real IUnknown, `NodeCount` 1, known device methods named failures; no rendering faked |
| Live entry run 12 | `docs/evidence/2026-12-02/2026-12-02-loader-live-12.md`; device created; first calls `GetCustomHeapProperties` (slot 26) then `CreateCommandQueue` (slot 8); same assert `+0x19f4f58` |
| N3 entry design | `docs/plans/N3-entry.md`; real host device, `GetCustomHeapProperties`, real queue, then the two named objects (`CreateFence`, `CreateCommandQueueX`); no placeholders |
| Real host device + queue (ADR 0013) | `src/hle/d3d12_xs.rs`; `RIPTIDE_D3D12_REAL=1` creates a host `ID3D12Device`; heap query answered; real direct queue; instrument kept for comparison |
| Live entry run 13 | `docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`; real device and direct queue accepted; next `CreateFence` (slot 36) and `CreateCommandQueueX` (slot 48); assert `+0x2478826` |
| Fences + console compute queues | `src/hle/d3d12_xs.rs`; real host `ID3D12Fence` (shared, 5 created), real host COMPUTE queues from `CreateCommandQueueX`; queue mapping logged once |
| Live entry run 14 | `docs/evidence/2026-12-02/2026-12-02-loader-live-14.md`; fences and four compute queues accepted; next `CreateCommandAllocator` (slot 9, DIRECT); assert `+0x2478b34` |
| Command allocator | `src/hle/d3d12_xs.rs`; real host `ID3D12CommandAllocator` from the console DIRECT kind; mapping logged once; console kind at `+0x10`; `Reset` forwards |
| Live entry run 15 | `docs/evidence/2026-12-02/2026-12-02-loader-live-15.md`; allocator accepted; next `CreateCommandListX` (slot 73, DIRECT desc, same allocator); assert `+0x2478b7b` |
| Command list + stream counters | `src/hle/d3d12_xs.rs`; real host graphics list from slot 73; Close/Reset at 9/10/139; allocator/list kind check with both kinds and caller; flags decoded; calls/lists/draws/dispatches/copies counted, first 20 calls traced |
| Run 16 attempt 1 | `docs/evidence/2026-12-02/2026-12-02-loader-run16-blocked.md`; `LOCK HELD` (PID 22804, lift-capture); runner built `719D2454�`; no title launched |
| Live entry run 16 | `docs/evidence/2026-12-02/2026-12-02-loader-live-16.md`; 581 lists created/closed (DIRECT/COMPUTE, kind pairing held); first list SyncBottom/SyncTop/Close; stream counts 591 calls, 0 draws/dispatches/copies; next frame pacing (`SetFrameIntervalX` 78, `ScheduleFrameEventX` 79); assert `+0x2478dee` |
| Frame pacing (ADR 0014) | `src/hle/d3d12_xs.rs`; host clock interval, per-kind ticks, origin frame tokens, zero stats; console offsets decoded |
| Live entry run 17 | `docs/evidence/2026-12-02/2026-12-02-loader-live-17.md`; 33,333 us interval and origin/flip schedules accepted; no wait; next `GetDescriptorHandleIncrementSize` (slot 15, heap type 0); assert `+0x19f4f58` |
| Descriptor increment + heap | `src/hle/d3d12_xs.rs`; host increment size (32 for CBV/SRV/UAV); real host `ID3D12DescriptorHeap` with console kind/count/flags/nodes and shader-visible preserved; no descriptor copy |
| Live entry run 18 | `docs/evidence/2026-12-02/2026-12-02-loader-live-18.md`; increment 32 accepted; first GPU resource `CreatePlacedResourceX` (slot 133, VA, state UNDEFINED); no heap call; assert `+0x19f4f58` |
| N3 resource policy (ADR 0015) | `docs/plans/N3-resource-policy.md`; real host resources, title placement first, named failure when unavailable, no silent copy; debug copy opt-in/labelled/counted; read/write split from the translator's measured in-place loss; write-heavy backing in ADR 0016 |
| Resource slice + live entry run 19 | `src/hle/d3d12_xs.rs`; slot 133 decodes the 56-byte description, classifies read/write, opens the title pages as a host heap and places a read-only resource; run 19's first resource is a 174 MiB write-heavy UAV buffer, refused by `RESOURCE-PLACEMENT`; no copy, assert `+0x19f4f58` |
| Architecture: D3D12 implementation, not a translator | `docs/ARCHITECTURE.md`; the split from the translator is memory placement and AOT shaders, not the API surface |
| Boot report format (failure first, entry fault fields) | `docs/BOOT_REPORT.md` |
| N0.2: `prepare()` ported (`riptide-loader`) | `docs/evidence/2026-12-02/2026-12-02-loader-prepare.md`; 3 prepare tests; clippy clean; ported from `victory-loader` with `NOTICE` |

## In progress

| item | state | evidence |
|---|---|---|
| N1: XMem export layer over `riptide-mem` | 13 exports bound; reservations, commits, physical allocation, mapping, refcounts and release go through `AddressSpace`; diagnostics/statistics still provisional | `crates/riptide-loader/src/hle/xmem.rs`; `2026-12-02-missing-classification.md` |
| N0: loader port | entry ran twenty-nine times; RPF storage, mounts, path logging, real device, queues, fences, allocators, command lists, pacing, descriptor increment/heap and the first-resource classifier done; bind-only is 31 HLE / 463 host / 72 title / 21 missing; run 22 created a real 174 MiB GPU-local resource, runs 24-29 hit the descriptor heap and its placement backing | `2026-12-02-loader-live-29.md`; `docs/plans/N3-entry.md`; ADR 0016; ADR 0017 |
| N3: first resource | slot 133 is implemented under the policy; read-occasionally resources are placed over title pages; write-heavy resources are real GPU-local committed resources, keyed by the title VA; run 22's buffer is the translator's 174 MB constants/skinning span | `docs/plans/N3-resource-policy.md`; ADR 0015; ADR 0016; `docs/evidence/2026-12-02/2026-12-02-loader-live-22.md` |
| N3: write-heavy backing (ADR 0016) | slice 1 creates the GPU-local resource and arms a page watch on the first mapping; run 22's pages were still `MEM_RESERVE` at creation, so the watch is pending and no CPU touch was reached | `docs/decisions/0016-write-heavy-backing.md`; `docs/evidence/2026-12-02/2026-12-02-loader-live-22.md` |
| N3: descriptor virtual heap (ADR 0017) | run 34 measured the title's CPU shadow at **10,485,760 bytes** (record size, not the 39,845,888 logical heap); the title wrote all 2,560 pages / 327,680 slots, max index **327,679**, free-list contents, no tail write, no boundary AV; the next 10 MiB region belongs to another allocation, so the earlier count was wrong; identity slots + copy-on-bind chosen | `docs/decisions/0017-descriptor-heap.md`; `docs/evidence/2026-12-02/2026-12-02-loader-live-34.md` |
| N3: descriptor shadow reproduced; init wall named | run 35 repeated the 10 MiB / 327,680-slot / max-327,679 shadow at `0x4d0000`; a first-chance VEH logged **zero** AV/illegal/stack/divide faults; the title stops at its own breakpoint `+0xcc2834` after three `MISSING-QAPI` providers from `+0x55de08c` | `docs/evidence/2026-12-02/2026-12-02-loader-live-35.md` |
| N3: descriptor status | **cap answered; bind path unproven.** CPU shadow 10,485,760 bytes / 327,680 slots, max index 327,679 (run 34); no virtual tail heap; `DESC-SHADOW-BOUNDS` refuses handles outside the shadow. Typed creation is partially proven: four null SRVs, a CBV and a UAV (run 47). There is still **0 draws, 0 executed binds, 0 descriptors copied at bind** | `docs/decisions/0017-descriptor-heap.md`; `docs/evidence/2026-12-02/2026-12-02-loader-live-34.md`; `docs/evidence/2026-12-02/2026-12-02-loader-live-47.md` |
| N3: typed view creation | runs 36-48: console slot 18 = SRV, 17 = CBV `(desc, handle)`, 19 = UAV `(resource, counter, desc, handle)`, 70/71 = placed SRV/UAV by title address; placed-heap handles translate to the host heap and the 32-byte descriptor is copied to the shadow; null views are zeroed without a host call; the first placed SRV targets the 174 MiB buffer at `0x37170000`; the title then asserts at `+0x19f4f58`, so the bind is still unproven | `docs/evidence/2026-12-02/2026-12-02-loader-live-48.md` |
| N3: shadow content contract (ADR 0018) | run 51: 23 recorded D3D12 calls all `hr=0x0`; assert site is `call sub_2478440; test al, al; jne; int3` with **no descriptor byte/format operand**; last view is a zeroed UAV; host-format shadow + identity copy-on-bind chosen; `DESC-NULL-WRITTEN=10` records the zeroed-null deviation; creation-time host call was unstable in runs 49/50 (D3D12Core AV), stable in run 51 | `docs/decisions/0018-shadow-content-contract.md`; `docs/evidence/2026-12-02/2026-12-02-loader-live-51.md` |
| N3: creation-path determinism / initialiser | **0 AVs in 40 current runs**; the prior 2/3 AVs targeted fixed `run.exe+0xa6303`, not the shadow or host handle, so the prime shadow-handle hypothesis is unsupported. One-shot probes show `sub_2478440` calls **our `device_vtable`**: slot 26 heap query returns the out pointer, slot 8 `create_command_queue` returns `S_OK=0`, and the false is in the `0x24787d1` tail continuation. Bind is gated. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0018 |
| N3: AV fault context | Run 49 dump: `R9/R15=0x232046c0220` host handle, `R12=0x8e40000` shadow, `R13=0x232046c0000` host_start; destination `run.exe+0xa6303` is a stack local in `.rdata`, not the shadow/handle. 0/50 current/pre-`7a9c817`. Probe-only AV at `+0x2478813` `[rax+0x180]`, `rax=device_vtable`, slot pointer low-32 match: pointer-width/truncation signature. PDB symbolization unavailable (binary overwritten). Bind gated. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0018 |
| N3: slot 48 plain vtable read | Run 59 read slot 48 with no patching: `value == create_command_queue_x` (`run.exe+0x2dcc0`), so the probe AV is an artifact; the continuation calls slot 48 four times as HRESULT (`jns`), matching the translator; the false is later in the continuation. Launcher now preserves runner.exe/run.pdb + hashes beside every dump. Bind gated. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0018 |
| N3: queues / helper / Device11 | Four `CreateCommandQueueX` queues: engines 1/2/3 queue 0 and engine 0 queue 1, distinct out handles, all S_OK; `0x4e9b660` is an HRESULT pass-through; Device11 QI now succeeds from the host but `+0x19f4f58` remains, so the false is later. Vtable dump behind `RIPTIDE_VTABLE_DUMP=1`. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0018 |
| N3: queue hypotheses + QI | Translator `create_x` copies `x.kind` with no engine mapping; the title passes kind=2 for all four queues, so engine 0/queue 1 is not a kind mismatch. Device11 QI lives in a separate function (`+0x2481ca0`), not the assert stack; host QI succeeds and `+0x19f4f58` remains. One-shot probes after the queues re-trigger the slot-48 probe AV, so the tail needs a non-patching trace. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0018 |
| N3: DXGI QI + run 86 | Console `IDXGIDevice` QI now returns a wrapper over the real host adapter (LUID via DXGI factory; host `GetAdapterLuid` writes the LUID through the out slot). Slots logged once: IDXGIDevice slot 7 GetAdapter, adapter slot 7 EnumOutputs, output slot 21 -> host PC slot 8 GetDisplayModeList. Trace wall still passes (1024 callbacks, global `0xd4b410000`). Next stop: caught C++ `0xe06d7363` + dump, then missing QAPI `973a344e`/`e349bd1a`/`b884675d`; 581 lists, 0 draws. SyncBottom/Top HRESULT not tested; bridge is ADR 0023 temporary. | `docs/evidence/2026-12-02/2026-12-02-dxgi-qi.md`; ADR 0023 |
| N3: typed-load lowering probe + runs 94-97 | `xbox.TypedLoad.i32` is opcode 138 on an `R16G16B16A16_UNORM` SRV; the translator lowers typed loads to `bufferLoad.f32` (68) + format conversion, or `rawBufferLoad` (139) for raw/structured. Three LLVM 15 rewrites (`bufferLoad.i32`, `rawBufferLoad`+extraction, `bufferLoad.f32`+conversion) all return `E_FAIL`; the **control** re-emitting the unmodified module also returns `E_FAIL`, proving the host cannot consume LLVM 15 bitcode (header `35 14` vs the original `21 0C`). Next: an LLVM 7-compatible bitcode writer (translator `emit/bitcode`), not the GFX10 path. Pre-pass unchanged; 48 PSOs, 0 draws. | `docs/evidence/2026-12-02/2026-12-02-typed-load-lowering.md`; runs 94-97 |
| N3: #66 console DXIL pre-pass + run 93 | The 49th shader is a valid `dxil-ms-xb2` module; the only `xbox.*` name outside the 48 host-accepted shaders is **`xbox.TypedLoad.i32`** (2 calls). `hle/shader.rs` char6-scans the bitcode against the evidence-based allow list and fails it as `SHADER-CONSOLE-ONLY` before the host call. Run 93 creates **48 real PSOs**, logs `SHADER-CONSOLE-ONLY intrinsic="xbox.TypedLoad.i32" ... E_NOTIMPL`, has no `Invalid record`/`Program aborted`, refuses the upload and deletes the dump; 0 draws. Port scope: 1 intrinsic, 2 calls; the other 29 are host-accepted. | `docs/evidence/2026-12-02/2026-12-02-shader-prepass.md`; run 93 |
| N3: #63 console compute-PSO slot 62 + runs 90/92 | Console slot `0x1f0` `CreateComputePipelineStateX` is wired to `riptide-render::pso::ComputePipelineDesc`/`PipelineDevice` and the host `ID3D12Device::CreateComputePipelineState`. Runs 90/92 create **48 real host PSOs**. The 49th blob (`XboxBvhBuilder+0x2c1b0`, 38,248 bytes, `DXBC`, blake3 `5e68767498c57eb6`, DXIL bitcode offset `0x70`/XDAT, bitcode 24,804) is rejected by the host LLVM (`Invalid record`; run 90 `E_OUTOFMEMORY`), so the next slice is console DXIL/GFX10 shader translation. 0 draws. | `docs/evidence/2026-12-02/2026-12-02-compute-pso-slot62.md`; runs 90/92 |
| N3: #57 breakpad block + dump cleanup + runs 88/89 | `WINHTTP.dll!WinHttpConnect` is replaced by a narrow stub: `NET-REFUSE host="submit.backtrace.io" count=1 -> ERROR_WINHTTP_NAME_NOT_RESOLVED (12007)`; no `HTTP Return code`, `result:`, or `WinHttpReadData` after it. The launcher prints `DUMPS removed=1 bytes=...` and leaves `temp` empty. Run 87 is the one upload that left (21,826,192 bytes, HTTP 200); the maintainer found 80+ retained dumps across the caches. ADR 0024. | `docs/evidence/2026-12-02/2026-12-02-upload-and-root-sig.md`; runs 88/89 |
| N3: #61 root-signature flags + CreateRootSignature + run 89 | The console desc carries `flags=0x03000000` (bits 24-25). The loader drops `0xff000000` on a copy (the translator's `CONSOLE_FLAGS`) and forwards to the host serializer: `ROOT-SIG ... flags=0x3000000 -> 0x0`, `E_INVALIDARG` gone. The host `Device.CreateRootSignature` then returns an object (`D3D12-ROOT-SIG object=... bytes=140`). Next wall: console slot 62 `create_compute_x` (`0x1f0`), the compute-PSO translation owned by #44. | `docs/evidence/2026-12-02/2026-12-02-upload-and-root-sig.md`; run 89 |
| N3: #51 caught-throw decode + run 87 | The `0xe06d7363` is `D3D12SerializeVersionedRootSignature` (console `d3d12_xs.dll` -> host `d3d12.dll`) returning `E_INVALIDARG` (`0x80070057`), thrown as an `int` from `XboxBvhBuilder.dll+0x213a1` via `game_scarlett_master.exe+0x2479455`. Breakpad catches it, writes and uploads a 21.8 MB minidump (HTTP 200), then the process exits (`timeout=False`, 0 draws). The three missing QAPI providers are the crash context, not the cause. Next wall: the desc the host serializer rejects (also blocks the first `ExecuteCommandLists`). `D3D12SerializeVersionedRootSignature` claim arity corrected 2 -> 3. | `docs/evidence/2026-12-02/2026-12-02-cpp-throw.md`; run 87 |
| N3: N2 cursor default + run 82 | No `RIPTIDE_POOL_DISPATCH`/`RIPTIDE_HOOK_TRACE`: the default registration bridge calls `xmem::map_pool_range`, 1024 callbacks fire, global `0xd4b410000`, final cursor `0xd4f410000`, summary `ranges=1 calls=1024`; no `+0x247af2d`. Next wall: `Device.QueryInterface IDXGIDevice` at `+0x2481cd5` -> `0x80004002`; 0 draws, 60 s bound. #31/#34/#37 untouched. | `docs/evidence/2026-12-02/2026-12-02-pool-probe.md` |
| N3: N2 pool cursor + run 81 | Dispatcher invokes title callback `0x56a2a60` at all 1024 64 KiB boundaries with the real 0x283 sub-block base `0xd4b410000`; callback writes `title+0x75e6ff0=0xd4b410000`, cursor ends `0xd4f410000`; no `BREAKPOINT span`, no `+0x247af2d`, no first-chance exception. Still gated by `RIPTIDE_POOL_DISPATCH` + registration hook; default is next. N2 un-parked in ADR 0003/0004. | `docs/evidence/2026-12-02/2026-12-02-pool-probe.md`; ADR 0003/0004 amendments |
| N3: 0x283 pool probe (runs 76-78) | Translator: `title+0x75e6ff0=0x21d04010000`, arrays `0xd0191ec00`/`0xd0191ed80`; the global is inside a 114 MiB `copystat` block at `0x21d02000000` (+0x2010000), serving the 0x283 `XMemVirtualAlloc` (`+0x1e1d4db`, size `0x89700000`). Native run 78: pool at `0xd49400000`; `0xd4b410000` and `0xd84010000` are already committed; `0x56a2a60` registered at `0x247ad64`, never invoked; global 0. Gap is the 64 MiB pool sub-block cursor + mapping callback, not a guard page/queue. | `docs/evidence/2026-12-02/2026-12-02-pool-probe.md` |
| N3: trace static half | The translator's 64 MiB `copystat` block is its own host allocation for the title's 0x283 pool (`+0x1e1d4db`, size `0x89700000`), not the 0x10000 XMem call; expected native block `0xd84010000` if the same offset. Our xmem reserves the pool at `0xd49400000` with no 64 MiB split. The filter `0x56a2a60` is a memory mapping/commit callback (status/VA check + next handler), not a guard fault or queue callback. No fake block. | `docs/evidence/2026-12-02/2026-12-02-trace-static.md`; ADR 0021 addendum |
| N3: callback allocation + runs 76/77 | The `0x10000` XMem at `+0x24786be` is `0xdd2b00000` in both our port and the translator, stored at `title+0x75e7020/28`, not the base. The only writer of `0x75e6ff0` is `0x56a2aca` in the deferred filter `0x56a2a60`; hooked at `0x247ad64`, never invoked, no guard fault. Translator's `0x84010000` follows a 64 MiB `victory_gpu::copystat` block, so the base is a GPU-side 64 MiB host block. Our path makes none; span stays `0x4000000`. No fake global/session/2 MiB split/slot 41. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0021 addendum |
| N3: task queue provider + run 74 | Real `073b7dcb` XTaskQueue/XAsync provider ported from the translator's `xasync.rs` (queue/port/worker, manual dispatch, delayed callbacks, terminate, monitors, process queue) with claims and tests; 98 tests, clippy. Run 74: trace count 2, arrays `0xd0191ec00`/`0xd0191ed80`, but global `0x0` (translator `0x84010000`) and `+0x247af2d` still reached. Necessary, not sufficient; recorded, not forced. No session/2 MiB split/slot 41. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0022 |
| N3: static call-site + run 73 | `0x247942b` is on the only success path (only nonzero return `0x247967a: mov sil,1` after it); the translator executes it. Diagnostics run 73 read `title+0x75e6ff0=0x84010000`, trace count `0x2`, arrays `0x191ec00`/`0x191ed80`, no int3. The naive `64 MiB + 0x84010000` check is false, so the async post-registration path skips the assert. The QAPI task queue (`073b7dcb`, `XTaskQueue*`) is the named HLE divergence; our HLE stubs it. No blind resume/session/2 MiB split; no slot 41. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0021 |
| N3: VEH experiment negative | `entry_fault` and `breakpoint_context` return `EXCEPTION_CONTINUE_SEARCH` for `STATUS_BREAKPOINT` and never terminate. Run 72 with the diagnostic VEH last still stops at `+0x247af2d` (`span=0x4000000`, `global=0`); the title's SEH consumes it (no `ENTRY FAULT`). The translator's last VEH saw no breakpoint, so its title does not execute the int3; the divergence is earlier/HLE, not the VEH or memory model. No blind resume; no session/2 MiB split. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0021 |
| N3: trace word wider scan | Exe + all 16 sibling DLLs: no `0x75e6ff0` immediate, absolute `0x14075e6ff0` or `.data` offset `0xdf4ff0`; only HTTP tracing (XCurl ETW, libHttpClient HCTrace); `chad`/`xmem` absent (audio/XMem); translator `prepare` has no BSS/runtime pointer patch; QAPI task queue/analytics/game events do not write the title BSS; no load config, no relocation at the word, `.xbld` is GRDK edition text. Writer still unidentified; no fake session, no memory split. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0021 |
| N3: span assert = trace canary | The global is `game_scarlett_master.exe` `.data` BSS at RVA `0x75e6ff0`; `main_base()` is the title, not `run.exe` (run 68 title base `0x7ff8c9ba4000`). Five direct refs, only the shutdown zero at `0x248d944`; no `lea`, immediate or data pointer, so the title cannot set it nonzero. The 64 MiB/2 MiB check is a canary for a missing runtime trace session, not a 2 MiB page-table split (ADR 0021). No renderer or memory-model change. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0021 |
| N3: console slot 127 + resource wrapper | Translator `create_committed3` is a **committed** allocation (heap, no title address); host QI for `ID3D12Device10` and PC slot 76; two 3840x2160 back buffers created (`flags=0x300005`, format 28, layout 3), SRV/RTV/UAV views accepted, first back-buffer SRV `DESC-EQUALITY equal=true`; the raw host pointer is wrapped in the console `ResourceObject`. Next stop is the title span assert `+0x247af2d` (`span + global <= 0x1fffff`). Bind gated. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0020 |
| N3: host slot audit + equality + slot 25 | `mod pc` names the PC `ID3D12Device` slots (SDK 10.0.26100.0); every `host_method` index is named and the fake test vtable uses the same names; run 65 placed SRV/UAV descriptor bytes are `equal=true` against a direct host call. Console slot 25 = `GetResourceAllocationInfo` (`f[25]`/`0xc8`); host is the same slot but `(this,out,...)` vs console `(out,this,...)`; real `size=33423360 alignment=65536` clears the `0x344196` assert. Next stop: console slot 127 `CreateCommittedResource3` at `+0x193e1ba`, breakpoint `+0xcc2834`. Bind gated. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0019 |
| N3: false named + host view slots | Static CFG of `0x2478440..0x2479682`: the selected false is `0x247934c: je 0x24787a9` with `ESI=0` from `0x247932b`; the callee `0x161cef0` returns false because `CreateCommandAllocator` at `0x161d0a0` returned `0x887a0005` with reason `0x887a0001` (`DXGI_ERROR_INVALID_CALL`). Root cause: host view calls used slots 15-19 instead of the PC 17-21; the placed SRV called `CreateRootSignature` and removed the host device. Fixed to 17/18/19/20/21 (placed SRV 18, placed UAV 19); run 64 clears `0x19f4f58`, all allocators succeed, next stop is missing slot 25 `GetResourceAllocationInfo` at `+0x344196`. Bind still gated. | `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`; ADR 0019 |
| N2: ring heap placement | placement contract known from the trace; implementation waits on N0/N1; temporal ring question parked until N4/N5 or a read/write trace | `docs/decisions/0003-ring-heap-evidence-gate.md`; `docs/decisions/0004-no-copy-fallback.md` |

## Blocked

| item | blocked on | evidence |
|---|---|---|
| N4: zero-error replay | our runtime's command IR; translator captures are post-translation host D3D12 and must not be a dependency | `docs/decisions/0001-reuse-or-rewrite.md` (hard constraint); `docs/evidence/2026-12-02/2026-12-02-translator-replay-detiling.md:14-38` |

## Not started

N3 AOT pack, N5 live swapchain, N6 polish.

## Numbers we are allowed to quote

| number | value | source |
|---|---|---|
| translator median, 1440p internal, RT on | 12.0 fps | maintainer brief; `riptide-hard-roads.md:10-25` |
| draws per frame | 5,800-6,800 | same |
| descriptor work per draw | 13.9 us (8.2 us views) | `riptide-hard-roads.md:15-16` |
| static BLAS rehydrated | 1,395 | `rt-m0-gate.md:91-96` |
| extracted triangles | 2,327,588 | `rt-m0-gate.md:162-165` |
| RT validation | 0 mismatches / 15,000 rays | `rt-m0-gate.md:210-219` |
| dump size | 37 x 64 MiB = 2.31 GiB | `rt-m0-gate.md:39-48` |
| page-directory entries | 36,025 | `rt-m0-gate.md:39-48`; verified `2026-12-02-page-directory-verify.md` |
| version-6 headers | 2,682 (4 / 251 / 1,395 / 762 / 270) | `rt-m0-gate.md:86-96`; verified `2026-12-02-page-directory-verify.md` |
| page entries round-tripped | 36,025 / 36,025 | `2026-12-02-page-directory-verify.md` |
| `riptide-dump` tests | 15 unit + 1 integration + 1 doc | `2026-12-02-page-directory-verify.md` |
| `riptide-mem` tests | 3 unit + 17 integration + 1 doc | `2026-12-02-riptide-mem-tests.md` |
| `riptide-pe` tests | 20 unit + 1 opt-in title test | `2026-12-02-loader-report-0.md` |
| title parse | 10 sections; 68 import modules / 587 symbols; 0 delay imports; 1 export `__XMemAllocationHooks__` at RVA `0x6844380`; 2 TLS callbacks | `2026-12-02-loader-report-0.md` |
| dry-run binding classes | 8 ours / 56 host / 4 title / 0 stub; 24 ordinal imports | `2026-12-02-loader-report-0.md` |
| ordinal table check | 23 WS2_32 ordinals map to names on local `ws2_32.dll` (sha256 `d4db�`); `GameInput.dll #1` is `GameInputCreate` | `2026-12-02-hle-ordinals.md` |
| `riptide-loader` prepare tests | 3 passed; BLAKE3 `b99f876b�`; DLL true, entry 0, imports 0, TLS callback 0 | `2026-12-02-loader-prepare.md` |
| HLE signature claims | 43 claims (13 xmem + 3 d3d12_xs + 8 kernel loader + 6 xgameruntime + GameInputCreate + DStorageGetFactory + 7 file-path + bind/connect/sendto/gethostbyname) | `crates/riptide-loader/src/bind.rs` |
| Binding plan | `Resolver`/`Resolution`/`BindReport`; first-failure lookup; 2 tests | `crates/riptide-loader/src/plan.rs` |
| Loader tests | 80 passed (14 modules; the d3d12_xs table covers both queues, the fence, the allocator, the command list, frame pacing, descriptor increment/heap, the heap query, the resource classifier and the GPU-local backing; the resource watch has its own guard-fault tests) | `cargo test -p riptide-loader` |
| Bind-only main (after xmem, virtual-memory config, kernel loader, input/storage objects, path logging, device, queues, fences and the allocator) | 31 HLE / 463 host / 72 title / 21 missing (first missing `chad.dll!XDspActivate`) | `2026-12-02-loader-live-15.md` |
| Bind-only title DLLs | all 0 missing; XboxBvhBuilder 1 HLE / 56 host; Bink 2 HLE / 58 host | same |
| TLS redirect | index 2, 53,246 loads patched | `2026-12-02-loader-bind-only.md` |
| Whiplash table | self-reported, UNVERIFIED; M0-M2 100%, M3 75%, M4 10%, M6 10% | maintainer message, 2026-12-02; ADR 0007 |
| XMem trace | 189,914 lines / 37,142 calls; frames 0..5790; 37 frame-0 calls | `2026-12-02-xmem-trace-analysis.md` |
| `D3D12ConfigureVirtualMemoryX` | flags 0, page_table_pages 4, preserved 0, range `0x10000..0x7ffffffeffff` | same |
| ring virtual run | 36,146 pages at `0xe1fe00000..0xead110000`; 2,259.125 MiB; all maps at frame 89 | same |
| ring physical pool | 6,345 pages `1,048,576..1,150,080`; 396.6 MiB; 29,801 aliases | same |
| ring frees | 0 `XMemFreePhysicalPages`, 0 `XMemFree` | same |
| scatter path | 909 calls; 75,822 non-zero, 40,793 zero/unmap | same |
| title imports | 68 DLLs, 587 symbols, all 12 `XMem*` | `2026-12-02-exe-import-census.md` |
| `__XMemAllocationHooks__` | RVA `0x6844380` | `2026-12-02-exe-import-census.md` |
