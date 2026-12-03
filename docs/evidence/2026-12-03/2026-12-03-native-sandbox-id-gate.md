# The sandbox id was the init gate; the next trap is a resource lookup

**Runs 173-174, 2026-12-03.**

## Run 173: the terminal was a title-side sandbox-id assert

The run used the 300 s bound, the list trace, and `-KeepDump`. The title ended
at **22.2 s** (`timeout=False`), with **2 presents**, `draws=0`,
`SetPipelineState=0`. The kept minidump's exception stream:

```text
STATUS_BREAKPOINT (0x80000003)
thread 0xed8
address riptide-image-b99f876b74d4a77f.dll+0x3dda76b
(title RVA 0x3dda76b)
crash log: Game State: Game Init, Frame: 0
```

Disassembly at `0x3dda76b` shows the trap after a `strncmp`:

```text
0x3dda746  call qword ptr [rip+0x29ba0f4]   ; strncmp
0x3dda74c  test eax, eax
0x3dda769  je   0x3dda76c
0x3dda76b  int3
```

The four decrypted keys are **`RETAIL`**, **`CERT`**, **`RKTR.99`**,
**`CERT.DEBUG`**; a final 4-byte fallback compares **`RKTR`**. A non-match
traps. The buffer is filled by the stub at `0x55deaf4`, which calls
`QueryApiImpl(provider e349bd1a-fc20-4e40-b99c-4178cc6b409f, iid
1861cf2e-e18b-4834-a9f5-b4a4e6efb4cf)` and then vtable `+0x20`. The loader
returned `NOT_SUPPORTED` (log line 57651), leaving the tag empty; the check
trapped at 0x3dda76b.

The pair is **`XSystemImpl` / `IXSystemImpl5`**. Vtable `+0x20` is the second
`IXSystemImpl` method, **`XSystemGetXboxLiveSandboxId`**. Microsoft documents
that a missing or inaccessible sandbox id **defaults to `RETAIL`**, and the
title's check accepts it. Returning it is the documented default, not an
invented identity.

## The fix

`crates/riptide-loader/src/hle/xgameruntime.rs` now returns the `XSystem`
object for provider `e349bd1a…` / iid `1861cf2e…`:

- slot 3 `XSystemGetConsoleId` — `E_NOTIMPL`, logs its slot;
- slot 4 `XSystemGetXboxLiveSandboxId` — writes `RETAIL\0`, returns `S_OK`
  (refuses a buffer shorter than 7 bytes);
- slot 5 `XSystemGetAppSpecificDeviceId` — `E_NOTIMPL`, logs its slot.

220 existing tests plus 3 new ones (221) pass; clippy and
`cargo check --workspace` are clean.

## Run 174: init advanced, no draw

```text
presents=64  (was 2)
removed=0
graphics PSOs=102
draws=0   SetPipelineState=0   draw-capable lists=0
Game Environment: prod  (was unknown)
```

The title ran **38.2 s** and 64 presents. It still records no draw. It then
trapped again: `STATUS_BREAKPOINT` at title RVA **`0x5707b8c`**, still
`Game Init`, `Frame: 0`. The trap is:

```text
0x5707b33  call 0x145204e60
0x5707b38  test rax, rax
0x5707b3b  je   0x145707b8c
...
0x5707b8c  int3
```

`0x5204e60` thunks to `0x34beb0`, a resource/streaming lookup that returned
null. That lookup is the next gate, not a compute shader.

## Compute is background, not a wait

586 compute (`Cs`) prepares still return `E_FAIL`, yet the title advanced 62
more presents and only trapped on identity/resource lookups. **The title does
not wait on the compute prepares.** No compute shader was added to the pack and
the 612 were not batched.

## Rules kept

- The sandbox id is the documented retail default; named, not fabricated.
- Pack/profile, slot pin, allocator fix, flag-1 deviation, `#52`, colour twin,
  placed contents, `#344`, `#447` and the debug-layer gap unchanged.
- `+0x3dda76b` is now decoded (sandbox-id tag check), not chased as an unknown.
- `#88` stays open: no `SetPipelineState`, no draw, no RT-87 pixels, no PSNR.
