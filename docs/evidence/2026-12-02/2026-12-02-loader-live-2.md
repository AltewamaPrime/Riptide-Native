# Live loader run 2: `xgameruntime.dll` load, then a title assert

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Lock: `C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock`
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-2`

## First failure

There was **no `MISSING-CALL`** this run. `D3D12ConfigureVirtualMemoryX` was called
and returned `S_OK`:

```text
graphics virtual memory flags=0 page_table_pages=4 preserved_bytes=0
```

Then the process ended without printing an entry-fault line. Windows recorded:

```text
Faulting application name: run.exe
Faulting module name: riptide-image-b99f876b74d4a77f.dll
Exception code: 0x80000003
Fault offset: 0x0000000005a91c21
```

`0x80000003` is `STATUS_BREAKPOINT`; `0x5a91c21` is a title RVA. Disassembly at
`game_scarlett_master.exe+0x5a91bd0` shows the title's own assert:

```text
0x05a91bd8: call 0x55dcf74
0x05a91bdd: test eax, eax
0x05a91bdf: js   0x5a91c21      ; int3
...
0x05a91c21: int3
0x05a91c22: jmp  0x5a91be1      ; continue
```

The call chain behind `0x55dcf74` reaches `LoadLibraryExW`:

```text
0x055e2a66: and   eax, 0x89240101   ; 0x89240101 when the handle is null
0x055e2a52: call  LoadLibraryExW
```

The wide name at `0x678e9a0` is `xgameruntime.dll`. The host has no
`xgameruntime.dll`, so `LoadLibraryExW` returned null, the title got
`0x89240101`, and asserted. This is a **dynamic console dependency**, not one of
the 24 statically imported missing symbols.

The run also confirms `D3D12ConfigureVirtualMemoryX` accepts the same inputs the
translator's XMem trace recorded (flags 0, 4 page-table pages, 0 preserved bytes).

## What this says about the classification

The table's order held again for the statically imported surfaces, but the title
depends on a DLL it does not import. A trap on an import cannot see that dependency;
the loader must answer `LoadLibraryExW("xgameruntime.dll")` itself.

## Implemented after the run

`crates/riptide-loader/src/hle/kernel.rs` now binds the loader calls the title
imports:

| import | behaviour |
|---|---|
| `LoadLibraryExW/A`, `LoadLibraryW/A` | console DLL names get a stable pseudo handle; title images return their mapped base; anything else goes to the host loader |
| `GetProcAddress` | pseudo handles resolve HLE exports; a name we do not implement logs `MISSING-EXPORT <dll>!<name> from <module>+0x<rva>` once and returns null; real modules go to the host |
| `GetModuleHandleW/A` | console names return their pseudo handle; title names return the mapped base |
| `FreeLibrary` | pseudo handles and our title images stay loaded, returning 1; real modules go to the host |

`crates/riptide-loader/src/hle/xgameruntime.rs` marks `xgameruntime.dll` as ours with
no exports yet, so the load succeeds and the first `GetProcAddress` names the first
runtime export the title asks for. Null is the correct failure for a lookup; the
title decides whether the export is optional, and the log names it either way.

Bind-only after the change:

```text
mode: bind-only
first missing: d3d12_xs.dll!D3D12XboxCreateDevice
bound: hle=21 host=470 title=72 missing=24
traps bound: 24
title xboxbvhbuilder.dll: hle=1 host=56 title=0 missing=0
title amd_fidelityfx_loader_xbox.dll: hle=3 host=19 title=0 missing=0
title libhttpclient.gdk.dll: hle=6 host=192 title=0 missing=0
title bink2scarlett.dll: hle=2 host=58 title=0 missing=0
```

## Call order so far

| run | first event | caller | result |
|---:|---|---|---|
| 1 | `MISSING-CALL d3d12_xs!D3D12ConfigureVirtualMemoryX` | `game_scarlett_master.exe+0x1e1cfe5` | `E_NOTIMPL`, `STATUS_BREAKPOINT` at `+0x1e1cfe9` |
| 2 | `LoadLibraryExW("xgameruntime.dll")` | title path at `+0x5a91bd0` | null handle, title assert at `+0x5a91c21` |

## Exact launch

Same lock-aware script as run 1, with
`$cache = 'C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-2'` and the release
`run.exe`. The lock was removed in `finally`; the next run must take it with
`CreateNew` again.

## Next

Run 3 will name the first `xgameruntime.dll` export the title resolves (the
`MISSING-EXPORT` line), or show that it proceeds past the load. Implement in that
order. `D3D12XboxCreateDevice` is still first in the static missing list but has not
been called.
