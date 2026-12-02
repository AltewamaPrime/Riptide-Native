# 0012: The D3D12 device is a boot instrument until the renderer lands

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0001 (reuse/rewrite), ADR 0007 (D3D12), ADR 0010 (storage)

## Context

Live run 11 (`docs/evidence/2026-12-02/2026-12-02-loader-live-11.md`) got past
`DStorage OpenFile` and the RPF files, then called

```text
MISSING-CALL d3d12_xs.dll!D3D12XboxCreateDevice from game_scarlett_master.exe+0x24785bc
```

and asserted at the new title RVA `0x19f4f58`. This is the device fork: the title
cannot continue without a device object, and the next calls will be device resources,
queues, lists and pipelines.

The translator's device (`victory-gpu/src/device.rs`) is a full ID3D12Device wrapper: a
160-slot table, host GPU objects, resource/descriptor/queue implementations. Porting it
now would mix boot with N3 and pull the renderer architecture forward without its
evidence.

## Decision

### 1. Creation succeeds with a labelled device instrument

`D3D12XboxCreateDevice(adapter, parameters, iid, out)` validates its arguments, logs the
interface version and IID, returns `S_OK`, and writes a static object whose first word is
a **160-slot table** matching the console device layout. The table size must match: the
title reads slots by offset.

`QueryInterface` clears its out pointer and returns `E_NOINTERFACE` with the IID logged;
`AddRef`/`Release` are real; `NodeCount` returns 1 (one node, as the console).

### 2. Every renderer method is a named failure

Queue, allocator, list, pipeline, descriptor, root signature, resource, fence, query,
signature, page-pool and feature methods log

```text
MISSING-D3D12 <method> from <module>+0x<rva> -> E_NOTIMPL
```

once and return `E_NOTIMPL`. No GPU object, resource, descriptor, capability or
completion is fabricated. A caller that ignores the failure gets `E_NOTIMPL`, not a
pretend device.

### 3. Instrument, not the renderer seam

The object exists to get past the creation check and to name the first device method the
title actually uses. It is **not** the renderer architecture: N3 owns the real device,
resources, queues and command IR. No game logic may build on this table. Each slot is
replaced only when N3 implements it, and the table is deleted then.

### 4. Real renderer is a milestone, not a stub

The renderer entry (adapter/device, one queue, resource model, command IR) is N3 work.
This ADR authorises only the creation instrument; it does not claim frames, resources or
feature support. A minimal device is legitimate here because the title treats failed
creation as fatal; it is not legitimate as the place where rendering is built.

## Consequences

- Run 12 gets past device creation and names the first device method (likely
  `CreateCommandQueue`, `CreateCommandAllocator` or `CheckFeatureSupport`).
- `D3D12XboxCreateDevice` moves from missing to HLE with a claim.
- N3 remains the owner of the real device and must replace this table, not extend it
  accidentally.

## Implemented (run 11)

`crates/riptide-loader/src/hle/d3d12_xs.rs` now returns the boot device:

- a 160-slot table, `IUnknown` real, `NodeCount` 1, and `out_of_line[0]` at `+0x18`
  non-zero (the byte the title checks before inlining a device call);
- known slots (`CreateCommandQueue`, `CreateCommandAllocator`, `CreateCommandList`,
  `CheckFeatureSupport`, `CreateDescriptorHeap`, `CreateRootSignature`,
  `CreateCommittedResource`, `CreateHeap`, `CreateFence`, `CreateQueryHeap`) log
  `MISSING-D3D12 <method>` once and return `E_NOTIMPL`;
- every other slot is a named generic failure. No GPU object or capability is faked.

`D3D12XboxCreateDevice` carries a signature claim; bind-only is 31 HLE / 463 host / 72
title / 21 missing.

## Run 12: the boot device named the N3 boundary

Live run 12 (`docs/evidence/2026-12-02/2026-12-02-loader-live-12.md`) created the boot
device successfully. The first device calls were `GetCustomHeapProperties` (slot 26,
`[rax+0xd0]`, caller `+0x2478713`) and `CreateCommandQueue` (slot 8, `[rax+0x40]`,
caller `+0x247878d`); both returned `E_NOTIMPL` and the title asserted at `+0x19f4f58`.
No resource or capability was faked.

Per the run-12 instruction, this stops the wrapper chain. The N3 entry
(`docs/plans/N3-entry.md`) makes the first real requirements explicit: a real host
device, real `GetCustomHeapProperties`, real `CreateCommandQueue`, then the first real
resource method. The ADR 0012 table is replaced by N3, not extended into a renderer.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-11.md` (call site and new assert).
- `victory-gpu/src/device.rs:125-180, 500-554` (creation and 160-slot table).
- `crates/riptide-loader/src/hle/d3d12_xs.rs`.
