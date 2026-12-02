# N3 entry: the first real device methods

- Status: entry design, 2026-12-02
- Trigger: live run 12 (`docs/evidence/2026-12-02/2026-12-02-loader-live-12.md`)
- Predecessor: ADR 0012 boot device

## What the title asked for, in order

`D3D12XboxCreateDevice` succeeded with the ADR 0012 boot device. The first device calls
were:

```text
call [rax+0xd0]   ; return address +0x2478713 -> GetCustomHeapProperties (slot 26)
call [rax+0x40]   ; return address +0x247878d -> CreateCommandQueue (slot 8)
```

Both returned `E_NOTIMPL`; the assert stayed at `+0x19f4f58`. This is the N0/N3
boundary: the title wants a device it can ask for heap properties and a command queue
before it creates resources.

## N3 entry requirements

The first real device must provide, in this order:

1. **Replace the boot device with a real host device.** Create a host `ID3D12Device`
   (12_2, one node, debug layer off) and return a console-shaped object whose methods
   forward to it. The ADR 0012 table is replaced, not extended.
2. **`GetCustomHeapProperties` (slot 26)** must answer real custom-heap properties for
   the requested node/heap type. The title uses the result to choose resource heaps;
   `E_NOTIMPL` is not acceptable once resources are created.
3. **`CreateCommandQueue` (slot 8)** must create one real `ID3D12CommandQueue` from the
   console queue description (source type, capacity, priority, name, the extra field).
   The queue object needs real `IUnknown`, `ExecuteCommandLists`, `Signal`, `Wait` and
   `GetTimestampFrequency`; other methods may fail by name.
4. **The next resource method the title calls** (likely `CreateCommittedResource` /
   `CreateHeap`, slot 27/28) is the next requirement. Do not create placeholder
   resources; a zeroed texture is indistinguishable from a black one.

## Design inputs

- **Host device:** D3D12 on the existing adapter; no Xbox-specific allocator yet. The
  page mapper is `riptide-mem`; resource placement policy is ADR 0004 (no copy
  fallback).
- **Queue mapping:** console queue desc → `D3D12_COMMAND_QUEUE_DESC`; one direct queue
  for the first run. Capacity/priority mapping is recorded in the queue log.
- **Heap properties:** map console memory pool/type to host `D3D12_HEAP_PROPERTIES`;
  low-memory profile from N1 is an input, not an afterthought (ADR 0007).
- **Instrument boundary:** until this device exists, the ADR 0012 table stays; it must
  not grow into a second renderer. N3 replaces it.
- **No fabrication:** no resource, descriptor, fence or completion is returned as if it
  existed. Named failures remain until the real implementation lands.

## Acceptance for the first N3 slice

- `D3D12XboxCreateDevice` returns a real host device with one node.
- `GetCustomHeapProperties` returns values the title accepts; `CreateCommandQueue`
  returns a real queue.
- The next `MISSING-D3D12` line names the first resource method; no frame, pipeline or
  resource content is claimed.
- Tests cover device/queue lifetime and heap-property mapping; clippy clean.

## Non-goals

Swapchain, command lists/bundles, root signatures, pipelines, shaders, descriptors,
BCPack decompression, frame timing and the N4 replay path. Those are later slices; the
entry only makes the device real enough for the title to ask the next question.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-12.md` (call sites and order).
- ADR 0012 (boot instrument and replacement rule).
- `victory-gpu/src/device.rs:125-180, 500-554` (creation and table).
