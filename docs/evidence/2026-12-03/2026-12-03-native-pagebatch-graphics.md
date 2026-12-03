# Page-mapping batches and the graphics root path

**Run:** 110, 2026-12-03.
**Pack:** `%TEMP%\opencode\riptide-native-53-release.hsh`
(release key `bacbbd27…`, built from the loader’s source revision).
No game data in the repository; no crash dump retained or uploaded.

## `Queue.CopyPageMappingsBatchX` (slot 31, `+0xf2cc7f`, return `+0xf2cc86`)

Reference: `public-v082/crates/victory-gpu/src/queue.rs:1192-1256`,
`queue/behind.rs:35-37`.

- **ABI:** `(this, count, batches, pool, pool_pages, flags)`.
  `PageBatch { destination: u64, count: u32, ranges: *const PageRange }`
  (24 B with the pointer’s padding); `PageRange { kind: u32, start: u32,
  count: u32 }` (12 B); pages are 64 KiB.
- **Kinds:** `0` map `count` pool pages; `1` map one pool page to `count`
  destinations; `2` unmap; `3` no-op. Destinations advance by
  `count * 64 KiB` per range.
- **Ownership and ordering:** the pool pages belong to the title; the
  mapping aliases their physical frames at the destination tiled heap (no
  copy). It is done **at once**: the reference maps immediately because the
  bytes of earlier submissions were already read; it does not record work in
  the queue.
- **PC path:** the reference **executes** the mapping through its page mapper,
  not a recorded no-op.

Our implementation is the real mapping in `xmem.rs::copy_page_mappings`:
`source_frames` reads the pool pages from the XMem model (`PageState::Mapped`
→ frame), `map_frames` calls the existing `map_pages` (host
`MapViewOfFile3` + model map, replacing committed destination pages), and
`unmap_frames` unmaps the model and the host view
(`UnmapViewOfFile2(MEM_PRESERVE_PLACEHOLDER)`). A source page that is not
mapped physical memory, a range outside `pool_pages`, an unknown kind or a
failed host map **fails by name** (`D3D12-QUEUE page mappings <reason> ->
E_INVALIDARG`); no fake `S_OK`. The loader test
`the_batch_decodes_and_fails_by_name` pins the null/non-pool/kind failures and
the kind-3 no-op.

Run 110:

```text
D3D12-QUEUE page mappings count=1 pool=0xe1c800000 pool_pages=99776
```

No failure line; the mapping executed.

## Graphics setters

- `SetGraphicsRootSignature` / `SetGraphicsRootDescriptorTable` are
  stage-aware: for a translated graphics PSO the translated root and the
  declared `b0` dwords are bound (`SetGraphicsRoot32BitConstants`); otherwise
  the title’s root and host GPU table handle are forwarded.
- The translated table’s base is the **host GPU start** of the bound heap,
  because that is what `GetGPUDescriptorHandleForHeapStart` returns to the
  title (the earlier console-shadow base was wrong for a translated bind).
- `RSSetViewports`, `RSSetScissorRects` and `OMSetBlendFactor` forward to the
  host PC slots 21/22/23.
- `ListNative` now carries the pipeline stage; the compute setters only use a
  compute translated pipeline, the graphics setters only a graphics one, so a
  cross-stage root/table goes to the title’s host object.
- Unit test `a_graphics_table_maps_into_b0` pins the graphics table
  declaration → `b0[0] = 0x60` and the translated root’s constants parameter.

Run 110: the four setters are no longer `MISSING-D3D12` (each count 0), the
graphics list reaches the host, and there is no device removal.

## Run 110

```text
pso=54  translated=1  registered=1  removed=0
native_refused=259 (unique; + #53 = 260 reached)
EXCEPTION first = 0
```

#52 `162216b9` is accepted at call #46. The run reaches `+0xf2cc4b` and
`+0x3dda76b` (not chased). The 219 run-102 census is fully covered, including
all five previously unreached tail hashes (`17fba369…`, `305809281…`,
`6b60e764…`, `7dfd9a07…`, `e4d850a7…`); the remaining 41 of the 260 are new
native containers submitted by the further graphics/Bink path. The 219 are not
batch-translated: only #53 is in the pack, every other native container is
refused by name.

## Pack/source-revision rule

The key includes `translation_fingerprint()`: the translator source hash, its
`VICTORY_*` switch values, and the translation settings. A **formatting-only**
shader change therefore changes the key: the earlier pack (`0ecc2a…`) no
longer matched after the source hash changed, and run 107 refused every native
container by name:

```text
SHADER-PREPARE native console shader: native container <key> is not in the
translation pack: pipeline <key> (Cs) is not in the pack
```

The pack must be rebuilt with the loader’s source revision; the runtime
refuses a mismatched pack by name rather than translating or silently
skipping.

## Rules kept

- The five tail containers are now reached because the run got there, not
  because they were batched.
- #52 stays on the bitcode path; `+0xf2cc4b` stays unchased; colour twin,
  placed contents and `#344` remain open.
