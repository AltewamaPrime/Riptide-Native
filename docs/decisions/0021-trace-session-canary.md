# 0021: The `+0x247af2d` span check is a trace-session canary

- Status: accepted (2026-12-02, after run 68)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0002 (page table/XMem), ADR 0003 (ring heap), ADR 0004 (no copy), `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`

## Context

Run 68 stopped at `game_scarlett_master.exe+0x247af2d` in `0x247ad10`, a trace/telemetry
buffer registration called from the initialiser at `0x247942b`. The fault-time values are
`low=0`, `high=0x4000000`, `span=0x4000000`, `global=0`; the check is
`span + global <= 0x1fffff`, so it fails on the span.

The global is at `game_scarlett_master.exe+0x75e6ff0`, in `.data`. The `main_base()` the
runner uses is the title image, not `run.exe`: the module list starts with
`game_scarlett_master.exe` at `main.base()` and `run.exe` is not in it. In run 68 the
title base is `0x7ff8c9ba4000`, so the global is at `0x7ff8d10fcff0`. The word is in BSS
(the `.data` raw bytes end before that RVA).

A full `.text` scan found five direct references to the global: the assert load, two
shutdown comparisons, the shutdown zero, and a callback compare. There is **no** `lea` to
the global, no immediate address, no data pointer to it, and the only store is the
shutdown zero at `0x248d944`. The title image cannot set it nonzero.

## Decision

Treat the assertion as a **canary for a missing console loader/runtime trace session**, not
as a size policy. On the console the session is established before this call and the range
is small; `0x4000000`/`0x5200000` are the not-yet-configured defaults. The title reads a
runtime-provided session pointer; the port does not provide it, so the word is zero and
the canary fires.

Do **not** split the memory model into 2 MiB units or change the D3D12 resource or
descriptor path for this assert.

## Evidence

- Module: `game_scarlett_master.exe`, section `.data`, RVA `0x75e6ff0`, BSS.
- Title base in run 68: `0x7ff8c9ba4000`; assert RIP `0x7ff8cc01af2d`.
- Five direct references; no `lea`, immediate or data pointer; only the shutdown zero.
- Import census: no trace/telemetry entry point; the QAPI providers are the GDK COM
  classes, and the only analytics one (`XSystemAnalyticsImpl`) is stubbed and exposes
  `XSystemGetAnalyticsInfo`, not a trace session.
- `0x5c8f990` registers a callback and the range; it does not modify the range.

## Consequences

- The next step is a **boot instrument**: identify and provide the runtime trace
  session/fixup. If a hardware write watchpoint is used, it only confirms that the title
  never writes the word.
- N1/N2 (page table, ring heap) is not implicated by this assert; do not code a page-table
  split from it.
- No renderer change, no bind copy.


## Scan scope and negative results (2026-12-02, after the module correction)

The "cannot write it" result is scoped to the executable only; this amendment records the
wider scan.

**Modules scanned.** The title directory has 16 DLLs. The runner maps six modules:
`game_scarlett_master.exe`, `Bink2Scarlett.dll`, `XboxBvhBuilder.dll`,
`amd_fidelityfx_loader_xbox.dll`, `libHttpClient.GDK.dll`, `XCurl.dll`. The other ten
siblings (CRT, AMD upscaler) are copied but not mapped by the runner. `chad.dll`,
`xmem.dll`, `xg_xs.dll`, `XCRDAPI.dll`, `GameInput.dll`, `xapu.dll` and `AcpHal.dll` are
not in the title directory; their imports are audio (XDsp/APU), XMem, DirectStorage and
GameInput, not trace.

**Reference scan.** All 16 sibling files and the executable were searched for the
little-endian immediate `0x75e6ff0`, the absolute `0x14075e6ff0` and the `.data`-relative
`0xdf4ff0`. There are **no hits in any module**. The search is a raw byte search of every
section, so it covers an immediate and a base+disp form; a constant split across
instructions or a base plus a different offset is not covered and would need a watchpoint.
A DLL would need one of those constants, or a title-provided pointer to the word; no
module forms the address and the executable has no `lea`, immediate or data pointer to it.

**Imports.** The only trace-shaped imports are HTTP tracing: `XCurl.dll` registers ETW
classic providers (`RegisterTraceGuidsW`, `TraceMessage`, ...) and `libHttpClient.GDK.dll`
uses `HCTrace*`. Neither can reach the title's BSS. No loaded module imports a GPU
trace/telemetry API.

**Translator loader.** `victory-loader::prepare` patches only the file header, entry
point, import descriptor, bound-import directory, TLS callbacks and base relocations. It
does not patch title BSS or runtime pointers, and it has no reference to `0x75e6ff0`.
`victory-hle` implements the QAPI providers the title asks for: the task queue
(`073b7dcb`, `XTaskQueue*`), analytics (`b884675d`, `XSystemGetAnalyticsInfo`), game
events (`bbfbdcc7`, register/unregister/write_event), plus user/package/networking/
persistent storage. None writes the title BSS. The reference therefore does **not** name a
value for `0x75e6ff0`; do not fabricate a session object.

**PE loader metadata.** The image has no load config and no base relocation at
`0x75e6ff0`. `.xbld` is GRDK edition text (`_xbld_edition_*`), `.retplne` is retpoline
metadata and `.voltbl` is volatile metadata; none is a BSS fixup table. If the console
loader patches this word, the patch is outside the PE (package/runtime).

## Remaining candidates

The writer is still unidentified. The canary reading stands, but "console loader only" is
not proven: the console package/runtime loader, or a module not present in the title
directory, remains. The task queue is the likely **boot instrument** for the callback path
(`0x5c8f990` registration), but it does not write the BSS.

No watchpoint is spent yet: the DLL scan surfaced no writer. The next step is the console
package/runtime loader metadata or the translator's runtime state/assert handling, not a
memory-model split or a fake session.


## Translator reference run (2026-12-02, run 71)

One bounded read-only run of `victory-v082ours.exe` (profile `v082ours`) with the game
lock held: the title ran to 2048 presented frames in ~69 s with no `0x247af2d`,
first-chance, breakpoint, `int3` or crash line. The initialiser completed, so the trace
registration path is behind it and the working run does not stop on the assert. The
translator maps the cached image whose `.data` BSS at RVA `0x75e6ff0` is zero; `prepare`
does not patch it. The diagnostics watch is not in this build, so the value is the mapped
image's BSS, not a live watch read; the 2048 frames with that zero are the evidence that
the assert is non-fatal.

**VEH experiment (run 72): the instrument is not the cause.** `entry_fault` and
`breakpoint_context` both return `EXCEPTION_CONTINUE_SEARCH` for `STATUS_BREAKPOINT` and
never terminate. Moving the diagnostic VEH from first to last still stopped at
`+0x247af2d`; the title's SEH consumed the assert after our VEH (no `ENTRY FAULT`). The
first-VEH interference is ruled out.

The translator's VEH is last too, and its run 71 log has no breakpoint. A VEH runs before
SEH, so a reached `int3` would have been logged. The translator's title therefore **does
not execute the `int3`**: it either never reaches the trace registration or its runtime
global was written nonzero by the translator's HLE. The cached image is stock at
`0x247af2d` and its BSS at `0x75e6ff0` is zero, so a reached trace registration would
fail the check.

Remaining divergence: **earlier in the initialiser or an HLE response**, not the port's
VEH and not the memory model. Do not blind-resume at `0x247af2e`; the reference does not
prove the assert is benign, it proves the working run does not reach it. The next
diagnostic is a second translator run with a diagnostics watch or a hardware watchpoint
on `title_base + 0x75e6ff0`/`0x247ad10`; it needs approval. No session object, no memory
split, no renderer change.


## Diagnostics run 73: the call executes, the global is nonzero, the assert is skipped

Static call-site answer: `0x247942b` is on the **only success path**. The only nonzero
return is `0x247967a: mov sil,1` after the call; every early failure returns zero. The
translator's frames prove it passes the pre-call HLE checks, so it executes the call.

Run 73 (diagnostics build `victory-attrib.exe`, `VICTORY_WATCH`, lock held) reads:

```text
title+0x75e6ff0 = 0x84010000
title+0xa94390c = 0x2
title+0xa9439a8 = 0x191ec00
title+0xa9439b0 = 0x191ed80
```

The registration ran; the trace count and arrays are set; the global is nonzero. The
naive check `64 MiB + 0x84010000 <= 2 MiB` is false, so the assert was **not reached**:
the post-`0x5c8f990` path is asynchronous and does not return to the check. The
translator implements the QAPI task queue (`073b7dcb`, `XTaskQueue*`) in `xasync.rs`; our
HLE returns `NOT_SUPPORTED` for it. That is the named HLE divergence; no failed device,
queue, fence, allocator or XMem response differs before the call.

Next: implement/verify the task queue provider and check the trace registration; no
blind resume, no session object, no memory split, no renderer change.


## Addendum 2026-12-02 (runs 76/77): the writer is the deferred trace callback

The earlier "the title image cannot set it nonzero" is wrong: a `.text` scan keyed on
RIP-relative memory operands missed the store inside `0x56a2a60`, which writes
`[title+0x75e6ff0]` through a register (`0x56a2aca: mov [0x75e6ff0], rax`). A software
breakpoint on `0x56a2a60` shows it is the **deferred trace callback** registered at
`0x247ad64` via `0x5c8f990`; it is never invoked in our run, and no guard-page exception
occurs.

The `0x10000` `XMemVirtualAlloc` at `+0x24786be` is **not** the trace base: it returns
`0xdd2b00000` in both our port and the translator and is stored at
`title+0x75e7020`/`0x75e7028`. Translator run 73's `0x84010000` appears immediately after
`victory_gpu::copystat: a block of ours of 64 MB or more made ... mb=64`. The base is the
**64 MiB GPU-side host block**, allocated after the trace resource is prepared.

The canary's span depends on the trace region's commit cursor (the struct at
`[r8]`), not directly on the global. Our port makes no 64 MiB host block on this path, so
the cursor stays 0 and the span stays 64 MiB. The next slice is the 64 MiB host shadow and
the callback dispatch; do not force the global or split the memory model.
