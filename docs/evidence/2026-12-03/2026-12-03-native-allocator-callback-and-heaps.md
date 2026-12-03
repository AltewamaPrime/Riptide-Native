# Allocator callback and the descriptor-heap AV

**Runs:** 107 (callback only), 108 (callback + heap unwrap), 2026-12-03.
**Pack:** release `0ecc2a…` replaced by the current-source `bacbbd27…`
(`%TEMP%\opencode\riptide-native-53-release.hsh`), because a formatting-only
change to `riptide-shader` changes its source hash and therefore the pack key.
No game data in the repository; no crash dump retained or uploaded.

## Names

- **Console method:** allocator vtable slot 9 (`+0x48`),
  `SetAllocatorCallbackX(callback, context)`. Caller
  `game_scarlett_master.exe+0x1884fe`; the logged `+0x188501` is the return
  address. Run 108 passed `callback = image+0x55a5a10`,
  `context = 0xd041e47c0`.
- **AV:** `D3D12Core.dll+0x23742f` (module base `0x7ff8efd00000`), not our
  loader/HLE and not the title. Its string at `D3D12Core+0x2798e0` is
  **"Node mask mismatch between descriptor heap and command list."** The
  faulting code reads `[heap+0xd8]` (the heap's device) and `[device+0xc]`
  (its node mask) for each heap in the array.
- **Title call site:** `game_scarlett_master.exe+0x4e4cac2`,
  `call [list_vtable+0x100]` = console list slot 32,
  `SetDescriptorHeaps(2, heaps)`. The array held our **console heap
  wrappers**, which our new `list_heaps` forwarded to the host unchanged.

So the AV was in the host, but caused by our `SetDescriptorHeaps` forwarding:
the console wrapper's `+0xd8` is not a host device pointer. It was not the
allocator callback.

## Reference

- `public-v082/crates/victory-gpu/src/list.rs:1637`:
  `f[9] = object::ignore as *const (); // 0x48 allocation callback`.
- `leonida/runtime/shims/d3d12_xs_device.h` (public ABI note): allocator slot 9
  is `SetAllocatorCallbackX(callback, context)`; the proxy **records** the
  callback and context and returns `S_OK` **without invoking** on the
  PC/Vulkan path.
- `leonida/docs/d3d12x-vtables.md`: “the allocator's slot 9 (callback,
  context)”.

## Implemented

`AllocatorObject` gains `callback`/`context`. `allocator_allocation_callback`
stores them for the allocator's lifetime and returns `S_OK`, logging
`D3D12-ALLOCATOR callback allocator=… callback=… context=… -> S_OK
(recorded; host allocator allocates internally)`. A null allocator returns
`E_INVALIDARG`. The unit test
`the_allocator_callback_records_callback_and_context` pins both fields and the
null refusal.

The callback's **invocation** ABI is not known: the passed pointer
`0x55a5a10` lands inside the `.pdata` function `0x55a4fb0..0x55a5ac9` (a sort
loop), not at a function entry. The host allocator allocates its command
memory internally, and the reference does not invoke it on the PC path, so we
record it and do not call it. A future path that must invoke it has to name
that ABI there rather than guess it.

## The fix that removed the AV

`list_heaps` now unwraps every console descriptor heap through
`descriptor_heap_parts` (vtable check + `host` field) and passes the **host**
heaps to the host `SetDescriptorHeaps`. A foreign heap fails by name
(`NATIVE-BIND heaps[i]=… is not a descriptor heap wrapper -> E_NOTIMPL`).
The translated binding's heap base is the **console** heap `start`, which is
what the title's table handles are relative to.

## Runs

Run 107 (callback setter only, pack key matched): the callback is recorded,
but the `D3D12Core+0x23742f` AV persists; `native_refused=41` before the stop,
`pso=53` (the pack key had to be rebuilt before the callback run; the
matching-pack run is 107b/108).

Run 108 (callback + heap unwrap):

```text
pso=54  failed=0  translated=1  registered=1  removed=0
native_refused=213 (unique; + #53 translated = 214 of 219 reached)
callback=3 recorded   EXCEPTION first = 0
#52 162216b9 accepted at call #46
```

The run reaches **`+0xf2cc4b`** (the Bink path-key assert) and then
**`+0x3dda76b`**; neither is chased. The next named missing call is
`Queue.CopyPageMappingsBatchX` (queue slot 31) at `+0xf2cc86`; the graphics
list setters (`SetGraphicsRootDescriptorTable`, `RSSetViewports`,
`RSSetScissorRects`, `OMSetBlendFactor`) are also still missing and are the
next graphics slice.

## 41 vs 213 vs 219

The run-107b `native_refused=41` was the prefix of the family submitted
before the descriptor-heap AV. After the unwrap the same run submits 213
unique native containers that the pack refuses (plus #53 translated):
214 of the 219 census. The five not reached are the run-102 tail:

```text
17fba369586b4b79  305809281f57812f  6b60e7642632c2b9
7dfd9a07e164f011  e4d850a7baf18270
```

The 41 is a subset of the 213, not an additional set.

## Boundary

- The allocator callback is a real recorded setter, not a bare stub; its
  invocation ABI is not guessed.
- #52 stays on the bitcode path. The 219 are not batch-translated; only #53 is
  in the pack.
- `+0xf2cc4b` stays unchased; colour twin, placed contents and `#344` remain
  open.
