# N3 entry: the first real device and queue

- Status: entry design, 2026-12-02; first slice implemented and run 13 complete
- Trigger: live run 12 (`docs/evidence/2026-12-02/2026-12-02-loader-live-12.md`)
- Predecessor: ADR 0012 boot device; decision ADR 0013

## What the title has asked for, in order

The instrument only let through what the title actually calls. That list is the
specification, and it is short:

```text
run 1   D3D12ConfigureVirtualMemoryX      implemented (graphics range)
run 11  D3D12XboxCreateDevice             implemented (boot instrument)
run 12  Device.GetCustomHeapProperties    slot 26, [rax+0xd0], caller +0x2478713
run 12  Device.CreateCommandQueue         slot 8,  [rax+0x40], caller +0x247878d
```

`D3D12XboxCreateDevice` succeeded in run 12; the first device calls returned
`E_NOTIMPL` and the assert stayed at `+0x19f4f58`. This is the N0/N3 boundary: the
title wants a device it can query for heap properties and give a command queue before
it creates resources.

## N3 requirements

In this order:

1. **Real host device behind a switch.** `D3D12XboxCreateDevice` creates a host
   `ID3D12Device` with `D3D12CreateDevice` (feature level 12_0, the adapter the host
   picks, debug layer off) and returns a console-shaped object whose first 27 slots
   forward to it. The console slot table is kept, not replaced by host vtable
   pointers: the title calls console slots, and unimplemented slots still fail by
   name. The boot instrument stays the default (`RIPTIDE_D3D12_REAL` unset); the real
   path is selected with `RIPTIDE_D3D12_REAL=1` (or `tools/run-bounded.ps1
   -RealDevice`).
2. **`GetCustomHeapProperties` (slot 26)** answers honestly with host defaults: a
   custom heap type, CPU-visible (`WRITE_BACK`), no L0 residency (`pool = 0`) and the
   requested node mask. The arguments and the returned fields are logged. This is a
   query, not a fabricated allocation. Heap alignment is chosen when a heap is
   created (64 KiB, the `riptide-mem` page), not by this call.
3. **`CreateCommandQueue` (slot 8)** creates one real host `ID3D12CommandQueue` from
   the console 16-byte description and returns a console-headed queue object. It has
   real `IUnknown`, a real host queue for `GetTimestampFrequency`, and the console
   description at slot 26. `ParentDevice` returns the console device wrapper.
   `ExecuteCommandLists`, `Signal` and `Wait` keep failing by name while command
   lists and fences are still instrumented: forwarding a console pointer to a host
   queue would be a crash dressed as a submission.
4. **The next resource method the title calls** is the next requirement. The next run's
   first `MISSING-D3D12` line names it.

## Run 13 result: the next two requirements

Run 13 (`docs/evidence/2026-12-02/2026-12-02-loader-live-13.md`) met the first slice:
a real host device was created, the heap query was answered for kinds 1, 2 and 3, and
the direct queue (`kind=0`) was created from the console descriptor. The title then
asserted at `+0x2478826` because `call [rax+0x180]` returns `E_NOTIMPL`; that is slot
48, `CreateCommandQueueX`, with the console compute-queue description
`{kind=2, flags=0, engine=1, queue=0}`. In the same interval it also called
`call [rax+0x120]` (slot 36, `CreateFence`) from `+0x1d0b300`.

The next requirements, both real device objects and neither a resource:

1. **`CreateFence` (slot 36)** must create a real host `ID3D12Fence` from the console
   initial value and flags and return a console-headed fence object with real
   `IUnknown`, `GetCompletedValue`, `SetEventOnCompletion`, `Signal` (for CPU-side
   signalling) and the host fence behind it. `Queue.Signal`/`Queue.Wait` may then
   forward fence objects that are ours; until then they keep failing by name.
2. **`CreateCommandQueueX` (slot 48)** must map the console descriptor
   (`kind/flags/engine_or_pipe/queue`) to a real host command queue, the same object
   shape as slot 8. The observed description is a COMPUTE queue with engine 1, queue 0.

No descriptor heap, allocator, resource or swapchain is created until the title names
one. The next run's first `MISSING-D3D12` line decides whether these two suffice.

## Design inputs

- **Host device:** D3D12 on the existing adapter; no Xbox-specific allocator yet. The
  page mapper is `riptide-mem`; resource placement policy is ADR 0004 (no copy
  fallback). Low-memory profile from N1 is an input (ADR 0007).
- **Queue mapping:** the console descriptor is the same 16 bytes as
  `D3D12_COMMAND_QUEUE_DESC` (`kind/priority/flags/node_mask`); it is passed to the
  host unchanged and logged. One direct queue for the first run; a host failure is
  returned, not papered over.
- **Heap properties:** the console custom-heap query is answered with values the host
  can honour; no memory is reserved. The first real heap creation maps the console
  pool/type to host `D3D12_HEAP_PROPERTIES`.
- **Instrument boundary:** the ADR 0012 table stays for every method not yet real. It
  must not grow into a second renderer; N3 replaces methods one named surface at a
  time.
- **No fabrication:** no resource, descriptor, fence, completion or command list is
  returned as if it existed. Named failures remain until the real implementation
  lands.

## Acceptance for the first N3 slice

- With `RIPTIDE_D3D12_REAL=1`, `D3D12XboxCreateDevice` returns a console-shaped
  device backed by a real host device with one node.
- `GetCustomHeapProperties` logs its inputs and returns custom/CPU-visible/no-L0
  properties; `CreateCommandQueue` returns a queue backed by a real host queue.
- The next `MISSING-D3D12` line names the first real resource method; no frame,
  pipeline or resource content is claimed.
- Without the switch, the instrument path is unchanged and still names the same
  methods.
- Tests cover both prefixes, the heap answer, the queue description and the
  instrument failure path; clippy clean.

## Non-goals

Swapchain, command lists/bundles, allocators, root signatures, pipelines, shaders,
descriptors, fences, BCPack decompression, frame timing and the N4 replay path. Those
are later slices; the entry only makes the device and one queue real enough for the
title to ask the next question.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-12.md` (call sites and order).
- ADR 0012 (boot instrument and replacement rule).
- `victory-gpu/src/device.rs:125-180, 500-554` (creation and table).
- `victory-gpu/src/queue.rs:27-45, 491-580, 1250-1300` (queue description and table).
- `victory-gpu/src/resource.rs:3859-3889` (custom heap query).
