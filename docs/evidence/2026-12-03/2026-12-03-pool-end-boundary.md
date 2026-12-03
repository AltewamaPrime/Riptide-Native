# The pool end is exclusive; the reference never checks it

**Run:** 93, 2026-12-03.
**Command:**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-93-pool-origin -RealDevice
```

Log: `%TEMP%\opencode\riptide-probe-93-pool-origin\stderr.log`.
No dump retained; no upload.

## What the reference does

`public-v082/crates/victory-gpu/src/resource.rs`:

- `register_page_pool` (`:3505-3520`) rejects a null out, zero pages and an
  unaligned address, then pushes `(address, pages)` and writes a 1-based handle.
- `unregister_page_pool` (`:3523-3531`) clears the slot.
- `create_at_address` (`:3540-3581`) checks only `desc != null` and
  `address != 0`, then calls `hand_out_resource` with
  `Backing::Address(address)`. It **never reads `PAGE_POOLS`**.

`PAGE_POOLS` is written at `:3515` and `:3524` and read nowhere else. So the
reference has **no boundary check**: `end` and `end + 1` are accepted like any
other nonzero address. That is not evidence of an inclusive range; it is an
absence of validation.

## Where the title's size came from

The pool size is title-owned, not an HLE value:

```text
game_scarlett_master.exe+0x2479690  ; platform size table
+0x24796bc: movabs r11, 0x185c00000  ; chosen when TLS/version check +0x75140 returns 0
+0x24796e2: cmovne r11, r9          ; alternative 0xf8900000
```

`+0x75140` reads `gs:[0x58]` and a version global; it is not an HLE call. The
runtime took the `0x185c00000` branch (run 92/93 registered
`pages=99776`, `bytes=6538919936`).

The title's pool helper `+0x1e6c110`:

```text
+0x1e6c14c: mov  rsi, rdx
+0x1e6c159: shr  rsi, 0x10       ; pages = size >> 16
+0x1e6c1f3: lea  r14, [rsi - 1]  ; the last page index
+0x1e6c213: mov  [global], r14d  ; the title keeps pages - 1 as its last index
+0x1e6c2b5: mov  r8d, esi        ; pages to RegisterPagePool
+0x1e6c2bb: call [rax + 0x250]   ; RegisterPagePool(this, 0xe1c800000, pages, out)
```

The title's own last index is `pages - 1`, so its range is
`[base, base + pages * 64 KiB)` — **exclusive**. `0xfa2400000` is one page past
its last index.

## Decision before the diagnostic

Keep the exclusive guard. The reference's `create_at_address` not checking the
pool does not make `end` inside it; the page count and the title's own
`pages - 1` both say exclusive. Widening the check to accept `end` would hide a
placement one page past the pool the title registered. The named failure stands:

```text
D3D12-PAGE-POOL resource va=0xfa2400000 outside every registered pool -> E_INVALIDARG
```

## Boundary test

`crates/riptide-loader/src/hle/page_pool.rs`:
`the_pool_end_is_exclusive` registers the title's own range
(`base=0xe1c800000`, `pages=99776`, `end=0xfa2400000`) and asserts:

- `containing(end - 1)` is inside (the last byte of the last page);
- `containing(end)` is outside (the next page);
- `containing(end + 1)` is outside.

This is the predicate the placement gate uses for the named failure.

## Run 93

Same first failure, no behaviour change:

```text
pso=53 removed=0 refused=0
D3D12-PAGE-POOL register ... from=game_scarlett_master.exe+0x1e6c2c1
D3D12-PAGE-POOL resource va=0xfa2400000 outside every registered pool -> E_INVALIDARG
BREAKPOINT rip=... game_scarlett_master.exe+0x5707b8c
```

## Next question

The title hardcodes `0x185c00000` and places a resource exactly at its exclusive
end. Either a second pool starts at `end` and its registration is pending (the
title may create the first resource before registering that pool), or the
title's allocator overruns its own last index. The size is not an HLE shortfall.
A diagnostic run that lets `end` through would show whether a second
`RegisterPagePool` follows; the committed guard stays exclusive until that is
proven.

## Open records

- The colour twin for a UAV write to a depth target is still unimplemented; the
  depth target currently loses the UAV bit for the host.
- Placed-resource contents remain unfilled until first use.
- `#344 pitch_texels` stays queued; no `xg.rs` change until the title call site
  is checked.


## Diagnostic outcome

Run 94 (`RIPTIDE_POOL_END_PROBE=1`):

```text
D3D12-PAGE-POOL register handle=1 ... end=0xfa2400000 ... from=+0x1e6c2c1
D3D12-POOL-PLACEMENT va=0xfa2400000 inside=none ending=#1 end=0xfa2400000
  xmem=Committed { backing: 186897, offset: 0 }
D3D12-POOL-END-PROBE allow va=0xfa2400000 pool=1 end=0xfa2400000
registers=1 (no second RegisterPagePool)
break5707=0
```

No second pool follows. `0xfa2400000` is **committed** in the xmem model. The
title's allocator places one page past its own last index, into a committed page.

## Final handling: named deviation

`pool_end_deviation(address, committed)` allows a placement only when

- `address` is exactly a registered pool's exclusive end (`ending_at`), and
- the address is `Committed` or `Mapped` in the xmem model.

`end + 1` and an uncommitted `end` stay outside. The gate sets
`pool_end_allowed` and logs:

```text
D3D12-POOL-END-DEVIATION va=0xfa2400000 pool=1 end=0xfa2400000 xmem=committed
  (the title places one page past its own last index; allowed only at the exact
  committed end; remove when the allocator places inside)
```

`RIPTIDE_POOL_END_PROBE=1` now only adds the verbose `D3D12-POOL-PLACEMENT` log
and the `D3D12-POOL-END-PROBE register` line; the deviation itself is default
and named, not a silent widening.

Removal condition: the title's allocator is shown to place inside its registered
range, or the pool is shown to be one page short and corrected, or the placement
is shown to be uncommitted.

## Run 95 (default)

```text
pso=53 removed=0 refused=0 break5707=0 deviation=1
D3D12-POOL-END-DEVIATION va=0xfa2400000 pool=1 end=0xfa2400000 xmem=committed
```

The `+0x5707b8c` breakpoint is cleared by default. The new first failure is the
audio path:

```text
MISSING-CALL dll=AcpHal.dll symbol=ApuCreateHeap from game_scarlett_master.exe+0x43ad938
BREAKPOINT rip=... game_scarlett_master.exe+0x43ad94e
```

The next wall is the APU heap, not graphics.
