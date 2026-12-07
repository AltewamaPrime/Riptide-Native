command: cargo test -p riptide-mem --quiet ; cargo clippy -p riptide-mem --all-targets -- -D warnings
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, rustc 1.98.1
result: the device-free page table implements reserve/commit/decommit/release/allocate/free/map/unmap/alias/query; 3 unit + 17 integration + 1 doc test pass (exit 0); clippy is clean (exit 0). The XMem ABI layer, Windows section provider and shader directory are not in this crate yet.

```text
== tests ==

running 3 tests
...
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 17 tests
.................
test result: ok. 17 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 1 test
.
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.22s; merged doctests compilation took 0.17s

== clippy ==
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.04s
```

== title expects / we implement / we invented ==

| ABI item | title expects | we implement | we invented |
|---|---|---|---|
| reserve/commit (`XMemVirtualAlloc`) | 64 KiB pages; reserve then commit; 32-bit range; 2 MiB alignment when asked | `reserve`, `commit`, `decommit`, `release`; page-aligned ranges; committed pages zeroed; decommit keeps the reservation | sparse `HashMap` page table; `Vec<u8>` backing pages; 47-bit model cap; host section/placeholder provider is still outside |
| physical pages (`XMemAllocatePhysicalPages`) | 64 KiB pages; 4 KiB frame numbers; multiple of 16; title keeps 21-bit `number >> 4` | `allocate_physical`, `PageNumber`, free-list reuse | page-number base `0x100000`; one backing page per physical page; no section-contiguous run yet |
| free physical (`XMemFreePhysicalPages`) | free by page number; mapped views stay readable until unmapped | `free_physical`; fails if any mapping still names the page | stricter than the reference: we refuse to free a mapped physical page (ADR 0002 invariant) |
| map (`XMemMapPhysicalPages`) | map n pages at an address, replacing what is there; null unmaps; return the address | `map`, `unmap`; target must be reserved; an existing mapping is replaced; refcounts follow | per-page model; the reference coalesces consecutive section slices into one host view, we do not yet |
| scatter (`XMemMapPhysicalPagesScatter`) | one page per address; page 0 or null unmaps that address | `map`/`unmap` per page; the ABI layer will loop | no batch fast path yet |
| alias (GPU page mapping) | map the pages shown at one address at another address | `alias`; snapshots the source physical pages, then maps the target | snapshot supports overlapping aliases; the reference has run/lazy variants we have not ported |
| query (`XMemVirtualQuery`) | report the state at an address; the exe itself does not import `XMemVirtualQuery` | `query` returns `Free`, `Reserved`, `Committed` or `Mapped` | the `Reserved`/`Free` distinction and the `PageState` names are ours |
| `XMemAlloc`/`XMemFree` + hooks | call the title's `__XMemAllocationHooks__`; alignment log2 in bits 24..28; bit 33 = 32-bit | not in this crate; the ABI layer will call the hooks | host heap above 2^40 for the default path; the header below the pointer |
| working set (`XMemGetWorkingSetStatistics`) | fill the documented struct and the budget fields | not in this crate; policy layer | `PagefileUsage` as used, 10+3.5 GiB / 7,776 MiB budgets; ADR 0002 flags this as a known lie risk |
| `D3D12ConfigureVirtualMemoryX` | 0x20-byte struct: flags/page_table_pages/preserved_bytes in, lowest/highest out; before graphics | not in this crate; runtime layer | the range must be the space `riptide-mem` owns, not the translator's host user space |
| `XMemTransferMemory`, `XMemIsToolsMemAvailable` | transfer standard memory within budget; tools memory 0 on retail | not in this crate; policy layer | only kind 0, round to 2 MiB; always 0 tools |
| read/write (data plane) | not an ABI call; the runtime and tests need bytes | `read`, `write`, crossing 64 KiB pages; writes through a mapping are visible to aliases | our interface, not the title's |

== limits ==
- No XMem export layer, no Windows section/placeholder provider, no shader directory, no D3D12ConfigureVirtualMemoryX handling.
- No run coalescing for consecutive section slices; `map` is one physical page per virtual page.
- `read`/`write` are for the model and CPU access; the GPU-side directory is a later serialization.
