# Translator loader and memory model — reuse map for N0/N1/N2

```text
command: static read of foxhound-polish/crates/{victory-loader,victory-pe,victory-core,victory-gpu,victory-hle/src/modules/xmem.rs}, foxhound-polish/docs/architecture.md, public-v082/docs/{memory-plan.md,rt-m0-gate.md,fork-ray-tracing.md}; no game launched, reference repo not modified
date: 2026-12-02
host: Windows x64 analysis host
result: The translator does not translate guest addresses: it maps the Xbox PE32+ image as a Windows DLL and runs it natively, then mirrors 64 KiB title pages into GPU arenas for shaders. No guest page allocator and no ring heap exist to reuse; only the PE/prepare/bind code, the page-table data model, and the xmem reference implementation are reusable.
```

All `victory-*` paths are under `foxhound-polish/crates/`; `public-v082` is the sibling
checkout. Nothing was executed against the title.

## 1. How the Xbox executable is discovered and loaded

**Discovery.** The user gives the executable or its folder. `title_executable` takes a
file as-is, or scans a folder for `.exe` files and, if several exist, keeps the one whose
name starts with `game` when exactly one does (`apps/victory/src/run.rs:78-103`). The file
is read whole and BLAKE3-hashed against known builds (`run.rs:147-155`); the title folder
is simply the exe's parent (`run.rs:229`). There is no package/XVC discovery.

**Parse.** `victory_pe::ImageInfo::parse` (`victory-pe/src/image.rs:126-226`) accepts
PE32+/AMD64 only (`:127-143`), captures sections and validates raw bounds (`:145-181`),
imports (`:188-191`), delay imports (`:192`), exports (`:193`), TLS (`:194`, `:394-432`),
CodeView (`:195-199`) and the loader fields `image_base`, `size_of_image`, `entry_rva`,
`stack_reserve/commit`, relocations and exception table (`:207-225`).
`rva_to_file_offset` is the only RVA→file mapping (`:233-245`); raw offsets are in
`victory-pe/src/layout.rs:7-98`.

**Prepare (pure).** `victory_loader::prepare` (`victory-loader/src/prepare.rs:44-114`) is
the portable core: parse the original, copy the bytes, set `IMAGE_FILE_DLL` (`:52-57`),
zero the entry point (`:58`), zero the checksum and clear `FORCE_INTEGRITY` (`:59-65`),
point the import directory at its null terminator and clear BOUND_IMPORT so Windows maps
but resolves nothing (`:67-84`), and clear the TLS callback pointer while making its DIR64
relocation a no-op (`:86-107`). The original hash and parsed info are kept beside the
patched bytes (`:109-114`); the output is `victory-image-<hash16>.dll` (`:27-32`). This is
byte-only and tested on any host (`:176-283`).

**Map.** `victory_loader::load` is the live entry point
(`victory-loader/src/windows.rs:55-95`). It writes the patched copy outside the repo
(`:56`; `victory-core/src/policy.rs:41-63`), calls `LoadLibraryExW` (`:64`), and returns
`LoadedImage`; `base()` is the OS-chosen module address (`:190-198`). Windows therefore
does the mapping, relocation, protections, static-TLS allocation and unwind registration;
we map no sections and apply no relocations ourselves. Images without relocations can fail
if their preferred base is taken (`:65-76`). Title DLLs are mapped the same way,
dependency-first, by recursion over imports (`:101-160`).

**Imports.** `LoadedImage::bind_imports` fills every IAT slot after mapping
(`windows.rs:222-280`); delay imports are bound eagerly so the title's helper never runs
(`:231-233`). Resolution is the `ImportResolver` trait (`resolve.rs:31-33`) with
provenance HLE/host/title (`resolve.rs:5-25`); unresolved symbols get a 32-byte stub that
names the import (`windows.rs:254-270`, `thunks.rs:1-13`). Slots are written with a
per-slot `VirtualProtect` because delay tables can sit in other sections (`:282-302`). The
concrete resolver is `HleResolver` + `WithTitleDlls` (`run.rs:223-228`,
`windows.rs:162-183`).

**TLS and entry point.** Exe-mapped-as-DLL means the image's static TLS index is not 0
(`tls.rs:1-8`). `redirect` rewrites every `mov r64, gs:[0x58]` to `call thunk[r]; nop4`,
one thunk per register, and forces `_tls_index` to 0 (`tls.rs:32-139`); thunks live in a
leaked page within ±1 GiB so rel32 reaches (`:143-171`). TLS callbacks are called manually
(`windows.rs:304-324`). `spawn_main` starts a `title-main` thread with the image's stack
reserve (min 1 MiB), attaches title DLLs, runs `DLL_PROCESS_ATTACH`, then jumps to
`base + entry_rva` as `fn(*mut c_void) -> u32` (`windows.rs:379-415`); `DllMain` runs only
for DLLs (`:326-352`).

## 2. Guest virtual address model

**No CPU translation exists.** Title x86-64 code runs in our process, so a title pointer
*is* a process VA (`victory-loader/src/lib.rs:1-11`). The "guest model" is (a) the address
constraints the runtime imposes and (b) the separate 64 KiB directory used only by shaders
that read raw 40-bit addresses.

**Constraints.** `address_range` (`victory-hle/src/modules/xmem.rs:78-85`): 32-bit requests
get `[0, 4 GiB)`, otherwise the floor is 4 GiB and the ceiling is 40 bits by default, or
`47 - field` bits from flags bit 12. `PAGES_2M` gets 2 MiB alignment (`:53-59`, `:98-107`).
Enforced with `VirtualAlloc2` + `MEM_ADDRESS_REQUIREMENTS` (`:98-160`).

**Page sizes.** Console page = 64 KiB (`xmem.rs:396-401`); physical-page numbers count
4 KiB frames, so a 64 KiB page's number is a multiple of 16 (`:753-756`, `FRAMES`); 2 MiB
pages are a flag (`:53-59`); host commit stays 4 KiB (`:2025-2038`).

**Physical pool.** `XMemAllocatePhysicalPages` creates a pagefile-backed section
(`SEC_RESERVE`, `SEC_COMMIT` under Wine) and issues opaque page numbers from `0x10_0000`
(`xmem.rs:681-751`). `XMemMapPhysicalPages` maps runs of consecutive slices of one section
into a placeholder with `MapViewOfFile3(..., MEM_REPLACE_PLACEHOLDER, ...)`
(`:1248-1315`, `:1963-2022`); scatter maps one page per address (`:1319-1355`). A run is
one view only while pages are consecutive slices of the same section (`runs`, `:827-848`;
`:1299-1308`); the same page may be shown at several addresses (`Slice`/`Shown`,
`:513-612`). There is no decommit entry; `VirtualFree` is intercepted for the GPU side
(`:2748-2761`), and reserve/commit is emulated with placeholders (`:113-129`,
`:2025-2038`).

**GPU directory (the mirror).** For shaders, `page = address >> 16`; the entry holds a copy
number +1 and the byte offset in that copy (`victory-gpu/src/memory.rs:298-312`). It has
`MEMORY_PAGES = 1 << 21` entries (128 GiB = 2^37) of two u32s
(`victory-shader/src/emit/shader.rs:65`, `memory.rs:79-82`, `:256-267`). Pages below
4 GiB or above the directory are refused (`:317-322`), and a page is accepted only if it
is committed and write-watched (`:323-330`), which distinguishes title memory from
arbitrary pointers.

**Page → host storage.** `Memory::map` (`memory.rs:357-423`) tries: a title buffer that
already has a whole-buffer copy (`shadow::in_buffer`, `:365-392`); a small title buffer
whose results must come back (`:394-405`); otherwise a 64 KiB slot from an arena
(`:406-423`). Arenas are 64 MiB host allocations, at most 3 GiB of held pages, with a
free list of `(copy, address)` (`:84-96`, `:425-444`). `shadow::by_address` creates the
host/GPU copy (`victory-gpu/src/shadow.rs:6240-6287`), capped at 4 GiB on the card unless
`VICTORY_MEMORY_CARD_MB` (`:6245-6263`). Diffs merge a dword at a time (`memory.rs:538-580`,
`:906-924`); title stores are taken at submission (`:647-690`).

**`pages.txt` / dump module.** `mod dump` is `memory.rs:1203-1309`. On `go` it copies each
arena to a shared buffer with `CopyBufferRegion` and writes `arena-<n>.bin` plus
`pages.txt` (`:1291-1304`, `:1277-1283`). A directory line is `page*65536`, arena index,
`held.at - arenas[arena].1` (`:1272-1275`); other lines are `walked`, `built`, `packed`,
`frame` (`:1261-1271`). The decoder is specified in `public-v082/docs/rt-m0-gate.md:39-60`:
`page = addr & ~0xffff`, `(arena, page_offset) = directory[page]`,
`offset = page_offset + (addr - page)`. The 2026-12-02 dump is 37 × 64 MiB = 2.31 GiB
with 36,025 directory lines (`rt-m0-gate.md:39-52`, `docs/journal.md:30-31`). No
`pages.txt` *reader* was found; only the writer.

**Two "arena" meanings.** The 64 MiB GPU page arenas with 64 KiB slots (`memory.rs:84`)
are not the 4 MiB upload arenas of 64 KiB blocks in `[4 GiB, 2^37)` (`upload.rs:18-21`,
`:57-88`), which place CPU-written memory where shaders can reach it under the directory
ceiling.

## 3. Who allocates guest memory; what is Xbox-specific

**The title allocates; the translator serves the API.** Exports are `XMemAlloc/Free`,
`…Default`, `XMemAllocate/FreePhysicalPages`, `XMemMapPhysicalPages[Scatter]`,
`XMemVirtualAlloc/Query`, `XMemGetWorkingSetStatistics`, `XMemTransferMemory`, plus
intercepted `VirtualFree` (`victory-hle/src/modules/xmem.rs:2781-2810`). `XMemAlloc` first
calls the title's own `__XMemAllocationHooks__` export from the main image (GTA VI exports
it, `:280-321`); otherwise `XMemAllocDefault` uses the Rust heap above 2^40 or
`XMemVirtualAlloc` for 32-bit (`:335-368`). Committed D3D12 resources also take memory
from `XMemAlloc` (`victory-hle/src/modules/d3d12x.rs:12-22`,
`victory-gpu/src/resource.rs:1020-1075`), so one allocator feeds CPU and GPU objects.

**Xbox-specific.** 64 KiB pages / 4 KiB page numbers / 2 MiB option (`xmem.rs:53-59`,
`:396-401`, `:753-756`). Reserved 64 KiB regions become placeholders filled later by
physical pages (`:113-129`); section pages commit lazily (`Section::commit_shown`,
`:462-486`; `commit`, `:2025-2038`). "Physical continuation": one view covers a run of
consecutive pages of one section (`runs`, `:827-848`; `:1299-1313`), and pages can be
aliased at another address (`map_alias`, `:1362-1456`), which is how the GPU maps title
pages into its tiled heap. 32-bit graphics memory stays in the low 4 GiB; ordinary memory
starts at 4 GiB (`:71-85`). Working-set reporting is approximate (limit from profile, used
= process `PagefileUsage`, `:2686-2708`); `XMemTransferMemory` tracks 2 MiB transfers only
(`:2727-2746`). Console budgets: X = 10 GiB GPU-optimal + 3.5 GiB standard, S = 7,776 MiB
(`victory-gpu/src/console.rs:15-27`).

**No continuing page allocator and no ring heap exist.** The directory is a *cache/mirror*,
not an allocator: `possible` refuses anything the title has not already committed
(`memory.rs:317-331`), and `map` only chooses where to keep a copy. The closest allocator
is the arena free list (64 MiB arenas, 64 KiB slots, `free.pop()`, `:406-444`), a host
free-list for mirror pages with no continuation or wrap semantics. `upload.rs:18-21`,
`:46-55` is a first-fit 64 KiB block allocator over 4 MiB arenas; `pool.rs:28-80` is a
64 MiB block/piece allocator for textures. Neither models the title's heap. No identifier
"ring heap" exists in the tree; the only rings are descriptor slots
(`descriptor/host.rs:189`, `:1993`) and the capture log (`capture.rs:84-112`).

Therefore N1's allocator must be new; `xmem.rs` is a working reference for the ABI, and
the 64 KiB / 4 KiB-frame / placeholder / run model is the part to copy. N2 has no ring
placement to reuse at all, only generic host allocators and the page-table model.

## 4. Coupling: what is not reusable as-is

**Portable.** `victory-pe` in full (only `object`), `prepare`/`PreparedImage`, the
`ImportResolver`/`Resolution`/`Provenance` trait and the thunk encoding (x86-64 code, so
Windows x64 in practice), plus the data shapes worth re-declaring: `Held`, `Packed`, the
directory entry (copy+1, offset), the dump line format, and the 64 KiB/40-bit constants
(`memory.rs:79-108`, `:155-178`; `rt-m0-gate.md:54-60`).

**Coupled.** `windows.rs` (`LoadLibraryExW`/`GetProcAddress`/`FreeLibrary`), `tls.rs`
(`VirtualAlloc`/`VirtualProtect`/`FlushInstructionCache`), `thunks.rs`
(`VirtualAlloc`/`DebugBreak`), and `threads.rs`, `crash.rs`, `write_sites.rs`,
`frame_rate.rs` (Windows/title-build-specific). `victory-gpu/src/memory.rs` is welded to
the live device, `HostList`, `HostHeap`, `Shadow`, `watch`, `upload`, `frame::current` and
D3D12 barriers (`memory.rs:69-77`, `:932-1105`, `:1207-1309`); the dump needs a live
device to copy arenas (`:1291-1304`). `xmem.rs` is an HLE module using Windows
sections/placeholders and calling `victory_gpu` for write tracking/remapping
(`xmem.rs:185-190`, `:726`, `:1002-1006`). `inplace.rs` opens title memory as a D3D12 host
heap and places a buffer over it (`inplace.rs:1-36`, `:313-324`) — the import-model
technique, but device-specific. The copy model itself is what Riptide replaces: title
memory is Windows pages, host copies are GPU buffers, 4–5 GB at 1440p
(`public-v082/docs/memory-plan.md:10-17`).

## 5. Licence

Workspace is **GPL-3.0-or-later**, `publish = false` (`foxhound-polish/Cargo.toml:11-12`;
GPLv3 text in `foxhound-polish/LICENSE`). Reuse into this GPL-3.0-or-later repository is
compatible: keep copyright notices, mark modified files, keep the combined work
GPL-3.0-or-later, and offer source.

Third-party crates that travel with the reusable pieces (licences read from local crate
sources, not a legal review): `object` 0.41 (Apache-2.0 OR MIT), `thiserror` 2 and
`anyhow` 1 (MIT OR Apache-2.0), `blake3` 1.8 (CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH
LLVM-exception), `tracing` 0.1 (MIT), `windows-sys` 0.61 / `windows` 0.62 (MIT OR
Apache-2.0), `tempfile` 3 (MIT OR Apache-2.0, tests only). Reusing `victory-core` config
also brings `serde`, `toml`, `tracing-subscriber`. `victory-gpu` additionally pulls
`zlib-rs` (Zlib), `mimalloc` (MIT), `victory-formats` and `victory-shader`; none are needed
for the loader or page-table model. No GPL-incompatible dependency was found on the
loader/PE path.

## Component table

| component | file:line | reusable for | why / coupling |
|---|---|---|---|
| PE32+ parser (`ImageInfo`) | `victory-pe/src/image.rs:126-226` | N0 | pure; `object` only; validates sections/imports/TLS |
| PE offsets / bounded reads | `victory-pe/src/layout.rs:7-98` | N0 | pure constants |
| `prepare` DLL-ification | `victory-loader/src/prepare.rs:44-114` | N0 | pure bytes; no OS/GPU |
| BLAKE3 identity + cache name | `prepare.rs:27-32`, `:109-114` | N0 | pure |
| Map as DLL; base/TLS setup | `victory-loader/src/windows.rs:55-95` | N0 (Win x64) | relies on Windows loader |
| Title DLL order | `windows.rs:101-160` | N0 (Win x64) | recursive import walk |
| Import binding + stubs | `windows.rs:222-302`, `thunks.rs:1-13` | N0 (Win x64) | IAT writes, x86-64 stub |
| Exe-as-DLL TLS redirect | `victory-loader/src/tls.rs:32-171` | N0 (Win x64) | code patching, `VirtualAlloc` |
| Start thread / entry | `windows.rs:379-415` | N0 (Win x64) | stack size, TLS/DllMain order |
| Repo-output guard | `victory-core/src/policy.rs:41-63` | N0 | keeps prepared images outside repo |
| Address-range policy | `xmem.rs:71-85` | N1 | 32-bit low 4 GiB, 40/46-bit ceiling, 2 MiB align |
| Reservation / lazy commit | `xmem.rs:87-199`, `:2025-2038` | N1 | placeholder + commit reference |
| 64 KiB physical pool | `xmem.rs:681-771`, `:753-756` | N1 | page numbers, sections, frame numbering |
| Mapping + continuation | `xmem.rs:827-848`, `:1248-1315`, `:1362-1456` | N1 | runs of slices; alias at another address |
| GPU page directory | `victory-gpu/src/memory.rs:79-108`, `:298-423` | N1/N2 | data model/address math; D3D12 coupling |
| Arena free-list | `memory.rs:406-444` | N1 (reference) | 64 MiB arenas, 64 KiB slots; not guest allocation |
| Upload block allocator | `victory-gpu/src/upload.rs:18-88` | N1 (reference) | memory in `[4 GiB, 2^37)` |
| `pages.txt` writer/format | `memory.rs:1203-1309`, `rt-m0-gate.md:39-60` | N1 | offline ground truth for a decoder |
| Host heap over title memory | `victory-gpu/src/inplace.rs:1-36`, `:313-324` | N2 (technique) | import model; D3D12-specific |
| Title allocator attributes | `victory-gpu/src/resource.rs:1020-1075` | N2 | page bits, alignment, memory type |
| Generic block pool | `victory-gpu/src/pool.rs:28-80` | N2 (reference) | block/piece allocator, no ring |
| Console budgets | `victory-gpu/src/console.rs:15-27` | N1/N2 | 10 + 3.5 GiB (X), 7,776 MiB (S) |
| Copy-model rationale | `public-v082/docs/memory-plan.md:10-17` | N1/N2 | why the copy model is replaced |

## What is UNVERIFIED

- **What N2's "ring heap" is.** No definition was found in the reference docs read, and no
  ring-heap allocator exists in the crates read. The N2 table rows are the nearest
  mechanisms, not a ring implementation.
- **Whether GTA VI's own allocator uses "continuing pages".** The translator delegates to
  the title's `__XMemAllocationHooks__`; it never inspects that policy.
- **The title's full import surface.** xmem exports no decommit call, but the exe's import
  table was not read here; a missing memory API would only show at bind time.
- **The dump counts** (37 arenas, 36,025 page lines) come from `docs/journal.md` and
  `rt-m0-gate.md`, not from re-reading the dump.
- **Whether a `pages.txt` reader exists elsewhere.** The `arena_scan` example named in
  `rt-m0-gate.md:12-19` is not in this checkout.
- **Licence texts** were read from local crate `Cargo.toml` files; not a legal review of
  every transitive dependency.
- **That the 2^37 directory ceiling covers every title allocation a shader may read.**
  `possible` refuses pages above `MEMORY_PAGES` (`memory.rs:317-322`), so memory between
  2^37 and 2^40 would be invisible to the by-address path.
