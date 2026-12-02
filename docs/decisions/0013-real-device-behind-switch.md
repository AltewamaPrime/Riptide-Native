# 0013: The real host device sits behind a switch, on the console slot table

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0012 (boot device), ADR 0004 (no copy fallback), ADR 0007 (D3D12),
  `docs/plans/N3-entry.md`

## Context

Run 12 named `Device.GetCustomHeapProperties` (slot 26) and `Device.CreateCommandQueue`
(slot 8), both `E_NOTIMPL`. The instrument had done its job: those are the surfaces the
title actually uses. The instruction for this step was to make the device and one queue
real without growing the instrument into a renderer, and to keep the instrument
available for comparison.

## Decision

### 1. Two modes, one console slot table

`RIPTIDE_D3D12_REAL=1` (or `tools/run-bounded.ps1 -RealDevice`) selects the real path;
unset is the boot instrument. Both modes return the same console-headed object and use
the same 160-slot table. The title always calls console slots; the table is not replaced
by host vtable pointers. Real methods forward to the host; every method not yet real
still logs `MISSING-D3D12 <method> ... -> E_NOTIMPL`. The instrument path remains the
default so runs stay comparable.

### 2. Real creation

`D3D12XboxCreateDevice` creates a host `ID3D12Device` with `D3D12CreateDevice`
(feature level 12_0, the adapter the host picks, debug layer off). The console IID is
logged and not passed to the host: the host is asked for `IID_ID3D12Device`, and the
title receives the console-shaped wrapper. A host failure is returned, not papered over.

### 3. Queries are answered; objects are real or named

- `GetCustomHeapProperties` (slot 26) is a query. It returns a custom heap type,
  CPU-visible `WRITE_BACK`, no L0 preference (`pool = 0`) and the requested node mask,
  and logs its inputs and output. No memory is reserved. Heap alignment (64 KiB, the
  `riptide-mem` page) belongs to heap creation, not this query.
- `CreateCommandQueue` (slot 8) creates a real host `ID3D12CommandQueue` from the
  16-byte console description and returns a queue object with the console header
  (list kind at `+0x10`), real `IUnknown`, real `GetTimestampFrequency`, the console
  description at slot 26 and the wrapper device from `ParentDevice`.
- The host's `CreateCommandQueue` is read from its own vtable (slot 8); the console
  IID is not forwarded, `IID_ID3D12CommandQueue` is requested instead.
- `ExecuteCommandLists`, `Signal` and `Wait` keep failing by name while command lists
  and fences are instrumented. Forwarding a console pointer to a host queue would be a
  crash dressed as a submission.

### 4. No resource before its name

No resource, heap, descriptor, swapchain, fence or command list is created until the
title asks for one by name and N3 implements it. No completion or contents are
fabricated. The boot table is replaced method by method, not extended into a second
renderer.

## Consequences

- Run 13 (`docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`) created the real host
  device and direct queue; the heap query was answered for kinds 1, 2 and 3.
- The next assert names `CreateCommandQueueX` (slot 48, console compute queue) and
  `CreateFence` (slot 36). Those are the next N3 requirements in
  `docs/plans/N3-entry.md`.
- The loader's job is finished when the title creates its own device and queue;
  everything after that is the renderer. This ADR does not claim a frame.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`
- `docs/plans/N3-entry.md`
- `crates/riptide-loader/src/hle/d3d12_xs.rs`
- `victory-gpu/src/device.rs:125-180, 500-554`; `queue.rs:27-45, 491-580`;
  `resource.rs:3859-3889`
