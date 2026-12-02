# Live loader run 6: storage factory accepted; assert moves to a graphics path

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-6`
- Runner: `sha256=5A877AABF9C258AA910C1DECAB5FBEDE0BDEB810EA4957171C646507B306D210`
  (equal to `runner-sha256.txt` and the report line)

## First failure

There was **no `MISSING-DSTORAGE` method**. `DStorageGetFactory` returned `S_OK` and a
non-null factory, and `SetStagingBufferSize` was accepted. The five runtime-area queries
and `RegisterDeviceCallback` repeated and were tolerated.

The title then asserted at a **new** RVA:

```text
Exception code: 0x80000003
Fault offset:   0x0000000002237178
```

The site is:

```text
0x223716c: mov  ecx, [rsi + 0xc]
0x223716f: call 0x6170            ; test ecx, ecx; setne al; ret
0x2237174: test al, al
0x2237176: jne  0x2237179
0x2237178: int3
```

It is a title-side check that a field at `[rsi+0xc]` is non-zero, inside a
graphics/feature-dispatch routine (`0x22370c0`), not a missing import and not a storage
call. The assert moved again: `+0x1d8e505` -> `+0x2237178`.

## Parsed, then bound

```text
runner sha256=5A877AABF9C258AA910C1DECAB5FBEDE0BDEB810EA4957171C646507B306D210
mode: entry
parsed: base=0x7ff8c9ba0000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=23 host=470 title=72 missing=22
traps bound: 22
title xboxbvhbuilder.dll: hle=1 host=56 title=0 missing=0
title amd_fidelityfx_loader_xbox.dll: hle=3 host=19 title=0 missing=0
title libhttpclient.gdk.dll: hle=6 host=192 title=0 missing=0
title bink2scarlett.dll: hle=2 host=58 title=0 missing=0
```

## ADR 0010 outcome: factory alone was enough

Run 6 did **not** name `OpenFile`, `CreateQueue` or any other storage method. The
factory object and `SetStagingBufferSize` were sufficient to pass this check. Per ADR
0010, storage stays a deferred milestone; no file, queue, status array or completion is
implemented or faked. The next storage work starts only when a run names a storage
method.

## What is known about the new assert

- It is not a missing import: no `MISSING-CALL` / `MISSING-EXPORT` line precedes it.
- It is not a storage failure: no `MISSING-DSTORAGE` line.
- It is a field check (`[rsi+0xc] != 0`) in a graphics/feature dispatch path.
- The title's own handler catches this breakpoint, so the loader's
  `SetUnhandledExceptionFilter` did not print `ENTRY FAULT`.

To name the caller chain and the value/register context on the next run, the runner will
install a **vectored exception handler** for `STATUS_BREAKPOINT` that logs RIP and the
first stack frames as `module+0x<rva>`, plus `rsi` (without dereferencing it), then
continues the search so the title's handler still runs. That is instrumentation, not a
title change.

## Call order so far

| run | first event | caller | result |
|---:|---|---|---|
| 1 | `MISSING-CALL D3D12ConfigureVirtualMemoryX` | `+0x1e1cfe5` | assert `+0x1e1cfe9` |
| 2 | `LoadLibraryExW(xgameruntime.dll)` | `+0x5a91bd0` path | assert `+0x5a91c21` |
| 3 | six `MISSING-EXPORT` lookups | `+0x55e2ae7`… | same assert |
| 4 | runtime exports real; `GameInputCreate` | `+0x59258c8` | assert `+0x5925915` |
| 5 | input method tolerated; `DStorageGetFactory` | `+0x592586e`; `+0x1d8e4f5` | assert `+0x1d8e505` |
| 6 | storage factory accepted | — | assert `+0x2237178` |

## Next

Run 7 with breakpoint-context instrumentation. The first failure line should then be
`BREAKPOINT rip=… <module>+0x2237178`, followed by the caller frames; that names the
graphics path instead of guessing it.
