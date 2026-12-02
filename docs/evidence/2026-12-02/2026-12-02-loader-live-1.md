# Live loader run 1: first missing call is D3D12ConfigureVirtualMemoryX

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Lock: `C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock`
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-1`

## First failure

```text
MISSING-CALL d3d12_xs.dll!D3D12ConfigureVirtualMemoryX from game_scarlett_master.exe+0x1e1cfe5 -> 0x80004001
```

The trap was called once, returned `E_NOTIMPL` (`0x80004001`), and the title
immediately raised a breakpoint:

```text
ENTRY FAULT rip=0x7ff8cb9bcfe9 game_scarlett_master.exe+0x1e1cfe9
ENTRY FAULT code=0x80000003
```

`0x80000003` is `STATUS_BREAKPOINT`: the title treats the failed configuration as
fatal at `game_scarlett_master.exe+0x1e1cfe9`, four bytes after the call site. No
second missing import was reached. `accept` was not called.

## Bind state before entry

```text
mode: entry
parsed: base=0x7ff8c9ba0000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=13 host=477 title=72 missing=25
traps bound: 25
title xboxbvhbuilder.dll: hle=1 host=56 title=0 missing=0
title amd_fidelityfx_loader_xbox.dll: hle=0 host=22 title=0 missing=0
title libhttpclient.gdk.dll: hle=0 host=198 title=0 missing=0
title bink2scarlett.dll: hle=2 host=58 title=0 missing=0
```

Static TLS was redirected (index 2, 53,246 loads patched) and the entry point ran.
The trap is an instrument, not an implementation: the report says `traps bound: 25`
and the missing count did not move.

## Call order

| order | import | caller | returned | next event |
|---:|---|---|---|---|
| 1 | `d3d12_xs.dll!D3D12ConfigureVirtualMemoryX` | `game_scarlett_master.exe+0x1e1cfe5` | `E_NOTIMPL` | `STATUS_BREAKPOINT` at `+0x1e1cfe9` |

Only one missing call exists in this run. The title stops on its failure, so the
other 24 traps are not exercised and the boot-path subset remains unknown below
this point.

## Was it guessable?

Yes. `D3D12ConfigureVirtualMemoryX` was the **first missing name in the bind-only
report**, and the classification table already placed the `d3d12_xs` group on the
boot path at N1. The run confirms the table's ordering instead of surprising it.

## Entry-fault context

`ENTRY FAULT last import ...` printed the last five IAT slots written during binding,
not the last five calls: `RtlVirtualUnwind`, `RtlLookupFunctionEntry`,
`RtlCaptureContext`, `InitializeSListHead`, `IsDebuggerPresent`. They are host imports
from the image's import order; they are not the call path. The call path is the
`MISSING-CALL` line, which names the caller.

## Exact launch

```powershell
$lock = 'C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock'
$cache = 'C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-1'
$runner = 'C:\Users\Nix\Desktop\VIctory-research\repos\riptide-native\target\release\examples\run.exe'
try { $lockStream = [IO.File]::Open($lock, 'CreateNew', 'Write', 'None') }
catch { Write-Output "LOCK HELD"; exit 5 }
try {
    if (Test-Path $cache) { Remove-Item -Recurse -Force $cache }
    New-Item -ItemType Directory -Force $cache | Out-Null
    $p = Start-Process -FilePath $runner -ArgumentList @(
        '--exe', 'C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe',
        '--cache', $cache
    ) -NoNewWindow -PassThru `
      -RedirectStandardOutput "$cache\stdout.log" -RedirectStandardError "$cache\stderr.log"
    if (-not $p.WaitForExit(120000)) { $p.Kill() }
} finally {
    $lockStream.Dispose()
    Remove-Item $lock -Force -ErrorAction SilentlyContinue
}
```

`run.exe` is the release build of `crates/riptide-loader/examples/run.rs`
(`cargo build --release -p riptide-loader --example run`). The cache holds the
prepared image, the title DLL copies, `stdout.log`, `stderr.log` and
`loader-report.txt`; nothing enters the repository.

## Next

Implement `D3D12ConfigureVirtualMemoryX` from the translator's `device.rs:197-230`:
validate the configuration, fill `lowest`/`highest` with the host user-space range,
return `S_OK`. The translator's implementation does exactly that; it creates no device.
Then request one more bounded run to learn the next call.
