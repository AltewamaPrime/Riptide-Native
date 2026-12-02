# 0x283 pool sub-block probe (2026-12-02, #13)

Two bounded runs. Game lock held for each, released in `finally`; no `victory` or
`game_scarlett_master` process remained.

## Translator probe

The diagnostics build `victory-poolprobe.exe` is the translator's `diag` build with two
diagnostic edits only: `copystat::name_big` logs `at` and raw frames, and the app watches
the title words. The launcher used the measured `v082ours` set through a temporary profile;
the cache is `%LOCALAPPDATA%\victory\v082ours\cache`. Raw log:
`C:\Users\Nix\AppData\Local\Temp\opencode\poolprobe-translator.out`.

```text
VICTORY-TRACE title+0x75e6ff0=0x0 count=0 array0=0x0 array1=0x0
VICTORY-TRACE title+0x75e6ff0=0x0 count=2 array0=0x0 array1=0x0
VICTORY-TRACE title+0x75e6ff0=0x21d04010000 count=2 array0=0xd0191ec00 array1=0xd0191ed80
```

The `copystat` lines before the global change:

```text
a block of ours of 64 MB or more made: ... mb=114 at=2323610861568
a block of ours of 64 MB or more made: ... mb=114 at=2323745079296
a block of ours of 64 MB or more made: ... mb=114 at=2323879297024
a block of ours of 64 MB or more made: ... mb=401 at=2324114178048
```

`2323610861568` is `0x21d02000000`; the global `0x21d04010000` is inside that 114 MiB
block at **+0x2010000**. The arrays are the same as our native run
(`0xd0191ec00`/`0xd0191ed80`). The 64 MiB/68 MiB blocks later in the log are other
sub-blocks (`mb=68`), not the trace pair.

The block is a host block of the translator's pool, not a title allocation: the title
call it serves is the 0x283 `XMemVirtualAlloc` of the same region our native run logs at
`game_scarlett_master.exe+0x1e1d4db` (`size=0x89700000 flags=0x283`). The translator's
stack frames for the 114 MiB block were not reliably symbolized (the diag build's PDB
does not resolve those optimized frames), so the exact shadow/pool function is not
named; the address relation to the 0x283 region and the title call is exact.

## Native probe (run 78)

```text
POOL-TRACE request base=0x0 size=0x89700000 flags=0x283 -> at=0xd49400000 reserve=false
  state=0x1000 protect=0x4 type=0x20000
  sub=0xd4b410000 state=0x1000 protect=0x4 type=0x20000
  expected=0xd84010000 state=0x1000 protect=0x4 type=0x20000
TRACE-WATCH title+0x75e6ff0=0x0 count=2 array0=0xd0191ec00 array1=0xd0191ed80
HOOK filter-register rip=...+0x5c8f990 rdx=...+0x56a2a60 r8=stack range r9=0x77002300002e00
BREAKPOINT span low=0x0 high=0x4000000 span=0x4000000 global=0x0
```

Both the translator-relative sub-block (`0xd49400000 + 0x2010000 = 0xd4b410000`) and the
older expected `0xd84010000` are **already committed** by our one flat reservation of the
0x283 pool. The global is still 0 because the port has no **64 MiB pool sub-block
boundary/cursor** and never invokes the mapping callback; the filter is registered but not
called. The run's command:

```text
RIPTIDE_TRACE_WATCH=1 RIPTIDE_XMEM_TRACE=1 RIPTIDE_HOOK_TRACE=1 RIPTIDE_POOL_TRACE=1
RIPTIDE_VIEW_EQUALITY=1 tools\run-bounded.ps1 -Cache ...\riptide-live-78 -RealDevice
```

## Conclusion

The gap is the N2 0x283 pool's 64 MiB host-block mapping/cursor and the mapping callback
`0x56a2a60`, not the 0x10000 allocation, not a guard page and not a queue dispatch. Do not
fake the block or write `0x84010000` by hand.


## Run 81: the pool cursor dispatch

The native runner was extended with a diagnostic cursor dispatcher. On the title's
registration of `0x56a2a60` (hook at `0x247ad64`), it invokes the title callback at every
64 KiB boundary of the live range, with a chain whose next handler returns the **actual**
0x283 pool sub-block base (`pool_283_base() + 0x2010000`). The callback writes the title's
global and cursor; the runner never writes `0x75e6ff0` itself.

```text
POOL-CURSOR start pool=0xd49400000 block=0xd4b410000 offset=0x2010000 size=0x4000000 arg=... cursor=0x0 context=0x898 unit=0x10000 callback=0x7ff8cf242a60
POOL-CURSOR i=1 boundary=0x0 chunk=0x10000 ... ret=0xd4b410000 cursor=0xd4b420000 global=0xd4b410000
POOL-CURSOR i=1024 boundary=0x3ff0000 chunk=0x10000 ... ret=0xd4f400000 cursor=0xd4f410000 global=0xd4b410000
POOL-CURSOR done count=1024 cursor=0x0 global=0xd4b410000
TRACE-WATCH title+0x75e6ff0=0xd4b410000 count=2 array0=0xd0191ec00 array1=0xd0191ed80
```

- 1024 boundaries and 1024 callback invocations; every one is logged with boundary,
  chunk, block, size, context, arg, status and the callback's return.
- The callback fired and wrote the global: `0xd4b410000`, the port-relative value inside
  the 0x283 block (`0xd49400000 + 0x2010000`); the final cursor is `0xd4f410000`
  (`block + 0x4000000`).
- No `BREAKPOINT span`, no `+0x247af2d`, and no first-chance exception in the run.
- The `POOL-CURSOR done` line prints the pre-loop `cursor` variable (0); the live final
  cursor is the `i=1024` line. This is a logging artifact only.

Command (cache `...\riptide-live-81`):

```text
RIPTIDE_TRACE_WATCH=1 RIPTIDE_XMEM_TRACE=1 RIPTIDE_HOOK_TRACE=1 RIPTIDE_POOL_TRACE=1
RIPTIDE_POOL_DISPATCH=1 RIPTIDE_VIEW_EQUALITY=1 tools\run-bounded.ps1 -RealDevice
```

The cursor dispatcher is gated by `RIPTIDE_POOL_DISPATCH` for this instrumented run; the
next step is to make the N2 cursor path the default once the hook is no longer diagnostic.


## Run 82: default-on, no dispatch flag

The registration hook is now installed by default (the loader's XMem bridge); the
dispatcher lives in `xmem::map_pool_range` and is not gated by `RIPTIDE_POOL_DISPATCH`.
Run 82 used only `RIPTIDE_TRACE_WATCH=1 RIPTIDE_VIEW_EQUALITY=1`:

```text
POOL-CURSOR start pool=0xd49400000 block=0xd4b410000 offset=0x2010000 size=0x4000000 unit=0x10000
POOL-CURSOR i=1    boundary=0x0       cursor=0xd4b420000 global=0xd4b410000
POOL-CURSOR i=1024 boundary=0x3ff0000 cursor=0xd4f410000 global=0xd4b410000
POOL-CURSOR summary ranges=1 calls=1024 this=1024 block=0xd4b410000 size=0x4000000 final_cursor=0xd4f410000 global=0xd4b410000
TRACE-WATCH title+0x75e6ff0=0xd4b410000 count=2 array0=0xd0191ec00 array1=0xd0191ed80
```

- No `RIPTIDE_POOL_DISPATCH` and no `RIPTIDE_HOOK_TRACE`; the boundaries/callbacks still
  fire, the global is `0xd4b410000`, and the aggregate line is `ranges=1 calls=1024`.
- No `BREAKPOINT span`, no `+0x247af2d`, no first-chance exception. The trace wall is
  passed in the default path.
- The per-boundary log is aggregated to the first four and the last boundary; the summary
  carries the count, final cursor and global.

## Next stop after the trace wall

The run continued to the 60 s bound with **0 draws**. The next named wall is:

```text
MISSING-D3D12 Device.QueryInterface IDXGIDevice from game_scarlett_master.exe+0x2481cd5 -> 0x80004002
MISSING-D3D12 List.SyncBottomOfPipeX from game_scarlett_master.exe+0x2478ba4 -> E_NOTIMPL
MISSING-D3D12 List.SyncTopOfPipeX from game_scarlett_master.exe+0x2478bc5 -> E_NOTIMPL
```

The `IDXGIDevice` QI is the first new unsupported call after the trace/list setup; it is
the DXGI/device path, not a trace resource. #31 is the contributor's host-only swapchain
layer; the console QI is a separate HLE slice. No new int3 or first-chance exception
appeared.
