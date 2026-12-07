# N2 RegisterPagePool contract

Status: implemented. The contract below is the shipped native behaviour:
`register` lives at
[`crates/riptide-loader/src/hle/page_pool.rs:67`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/page_pool.rs#L67),
and the device table wires slots 74/75 at
[`crates/riptide-loader/src/hle/d3d12_xs.rs:12327-12328`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/d3d12_xs.rs#L12327-L12328).
[Issue #905](https://github.com/Nixitov/Riptide-Native/issues/905) cites a
device-table range from a longer snapshot of the file (lines 20802-20803). That
range is not in the `upstream/master` tree at `d42dd79`; the same two
assignments are at
[`crates/riptide-loader/src/hle/d3d12_xs.rs:12327-12328`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/d3d12_xs.rs#L12327-L12328).
The sections below record what
the title calls, what the reference translator does, and why the port is stricter.
This documentation update touches no source file.

## Call site

The title calls device vtable `+0x250` (**slot 74**) at
`game_scarlett_master.exe+0x1e6c2bb`:

```text
0x1e6c2a0  mov rcx,[rip+0x68eda59]   ; device
0x1e6c2a7  mov rdx,[rip+0x53537fa]   ; address
0x1e6c2ae  lea r9,[rip+0x5353a13]    ; handle out
0x1e6c2b5  mov r8d,esi               ; pages (0x185c0 at the breakpoint)
0x1e6c2b8  mov rax,[rcx]
0x1e6c2bb  call [rax+0x250]          ; RegisterPagePool
0x1e6c2c1  test eax,eax
0x1e6c2c3  jns 0x1e6c2c6
0x1e6c2c5  int3                       ; title assert on a negative HRESULT
```

The conditional start-up path is `0x19f51a7 -> 0x5c4ceb0 -> 0x1e6c110` (distance
map `0x1e6c2bb` row). After a successful registration the same branch reaches
`0x1e6c2ef`, device slot `0x40` / 8 (`CreateCommandQueue`). The call is therefore on
the successful device/queue startup path, not an error-only probe.

Observed arguments in the live run:

```text
address = 0xe1c800000
pages   = 99776 (0x185c0)
out     = non-null; receives handle 1
bytes   = 6538919936 (0x185c0 * 0x10000)
end     = 0xfa2400000
alignment = 0x10000
modeled width = 40 bits
```

Source: `docs/evidence/2026-12-02/2026-12-02-typed-load-host-probe.md:1149-1200`;
`docs/evidence/2026-12-02/2026-12-02-distance-map.md:84`; implementation at
`crates/riptide-loader/src/hle/page_pool.rs:67`; issue #905.

## Translator implementation

`public-v082` at `70fb13b`, GPL-3.0-or-later, `crates/victory-gpu/src/resource.rs`;
the device table is `device.rs:540-541`:

```rust
/// Device method 0x250: `(address, page count, handle out)`.
pub(crate) extern "system" fn register_page_pool(
    _: This,
    address: u64,
    pages: u32,
    out: *mut usize,
) -> HRESULT {
    if out.is_null() || pages == 0 || !address.is_multiple_of(KIB_64) {
        return E_INVALIDARG;
    }
    tracing::debug!(address = format_args!("{address:#x}"), pages, "page pool");
    let mut pools = page_pools();
    pools.push(Some((address, pages)));
    // SAFETY: checked non-null; the title passes room for a handle.
    unsafe { out.write(pools.len()) };
    S_OK
}
```

Facts from that implementation:

- It validates only non-null `out`, non-zero `pages`, and 64 KiB address alignment.
- It records `(address, pages)` and writes a **1-based** handle.
- It does not record a kind, alignment, byte length or modeled VA width.
- It never consults the table in `create_at_address` (slot `0x428`, `device.rs:552`).
  The pool is **bookkeeping**, not a placement contract in the translator.
- `unregister_page_pool` is slot 75 (`0x258`); it clears the slot. Unknown handles
  return `E_INVALIDARG`.

The reference is a lineage source, not a specification: the missing range check is
why the native port adds one.

## Native implementation

[`crates/riptide-loader/src/hle/page_pool.rs:67`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/page_pool.rs#L67)
implements `register`; the record it stores is:

```rust
pub const PAGE_BYTES: u64 = 64 * 1024;
pub struct PagePool {
    pub base: u64,
    pub pages: u32,
    pub bytes: u64,
    pub alignment: u64,
    pub bits: u16, // smallest modeled VA width: 32, 40, or 41..47
}
```

The device slots are `table[74] = register_page_pool` and
`table[75] = unregister_page_pool` in
[`crates/riptide-loader/src/hle/d3d12_xs.rs:12327-12328`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/d3d12_xs.rs#L12327-L12328)
(around the vtable build).

`register(base, pages)`:

1. rejects `pages == 0` (`ZeroPages`);
2. rejects a base not aligned to 64 KiB (`Alignment`);
3. rejects `pages * 64 KiB` overflow or base+bytes overflow (`Overflow`);
4. requires the **whole** `[base, base + bytes)` in `xmem::modeled_range` — 32,
   40, or 41..47 bits (`OutsideModeledRange`);
5. appends `PagePool` to the table and returns the new `len()` as a 1-based handle.

A second registration of a duplicate or overlapping live range is rejected with
`RegisterError::Overlap` before the table is mutated; two handles for the same range
cannot be distinguished later. A non-overlapping adjacent range is accepted.
`unregister` only clears the named handle. It does not invalidate a resource that was
already created in the pool: that resource keeps the host range it was created with.
A new placement in that range after unregister is a named failure (no live pool).
Invalid `out`, zero pages, misalignment, overflow and an out-of-model range return
`E_INVALIDARG`; they do not write a handle.

For 40-bit placed resources, `create_placed_resource_x` (slot 133) requires the
address to be inside a registered pool and logs the owning handle; a 40-bit address
outside every pool returns `E_INVALIDARG`. The early 32-bit write-heavy resource is
unaffected. This is a **stricter native contract** than the translator: it makes the
registration useful for the placement path instead of accepting a pool that the
runtime cannot honor.

## What “registered” means

- The title stores the returned handle; no separate title call reads it in the
  observed start-up path.
- In the translator, registered means only “recorded in a bookkeeping table”.
  `create_at_address` accepts any non-zero address and never checks the table.
- In the native port, registered means “the table can later answer whether a 40-bit
  placement address belongs to a modeled pool”. That is the minimum that makes the
  record usable by the placed-resource path.
- Registration does **not** allocate GPU memory or commit pages. The normal XMem
  reserve/commit/map and resource-placement path still does that. A pool record is
  not a substitute for backing.

## Failure modes

| behaviour | immediate effect | later effect |
|---|---|---|
| blanket `S_OK` without recording | title passes `+0x1e6c2bb` | a later 40-bit placement has no pool; native check returns `E_INVALIDARG`; a translator-style path would accept an unmodeled address |
| blanket `E_NOTIMPL` | title takes `jns` false path and executes `int3` at `+0x1e6c2c5` | observed post-53-PSO crash; no draw |
| accept an unmodeled range | title passes registration | placement or XMem query later addresses memory the model cannot represent |
| accept zero pages / misalignment | title passes a malformed record | `containing()` can never hold the expected range; later placement fails or aliases the wrong region |
| duplicate/overlap registration | named `Overlap`; table unchanged | no second handle; the first registration remains authoritative |
| unregister while placements still use the pool | handle disappears; existing resources keep their created range | later 40-bit placements fail the native containing check |

The honest minimum is the shipped port: validate `out`, pages, alignment and the
modeled range; record base/pages/bytes/alignment/bits; write the 1-based handle; make
the 40-bit placement path consult the table; return `E_NOTIMPL`/`E_INVALIDARG` by name
for anything not representable. Do not return a blanket `S_OK`, and do not fabricate
a pool or backing.

## References

- [`crates/riptide-loader/src/hle/page_pool.rs:67`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/page_pool.rs#L67)
  (implementation and tests)
- [`crates/riptide-loader/src/hle/d3d12_xs.rs:4584-4645`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/d3d12_xs.rs#L4584-L4645)
  (slot 74/75 entry points)
- [`crates/riptide-loader/src/hle/d3d12_xs.rs:12327-12328`](https://github.com/Nixitov/Riptide-Native/blob/d42dd79ac05a1793018a142322fc49c4e1f0db23/crates/riptide-loader/src/hle/d3d12_xs.rs#L12327-L12328)
  (table wiring; #905 cites `20802-20803` from a longer snapshot)
- `crates/riptide-loader/src/hle/xmem.rs` (`modeled_range`)
- `docs/evidence/2026-12-02/2026-12-02-typed-load-host-probe.md:1149-1200`
- `docs/evidence/2026-12-02/2026-12-02-distance-map.md:84`
- #295 (contract), #343 (overlap semantics), #905 (status update)
- `public-v082` @ `70fb13b`, `victory-gpu/src/resource.rs` and `device.rs:540-541`,
  GPL-3.0-or-later
