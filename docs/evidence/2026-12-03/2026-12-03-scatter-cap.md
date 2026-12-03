command: cargo +1.98.1 test --locked -p riptide-mem --test replay
date: 2026-12-03
host: WSL Kali Linux; cargo 1.98.1 pinned; no GPU, no title
result: null-page scatter no longer allocates a duplicate vec![0;n]; a named 2^20-page cap rejects larger traces before the address list; the cap boundary reaches the length check, not the cap error.

# Null-page scatter cap (#342)

`XMemMapPhysicalPagesScatter pages=null` now sets `pages: None`. `apply` iterates the
already-parsed `addresses` vector and unmaps each entry; no `vec![0; n]` is created.

`parse` rejects `n > 2^20` with the named `scatter n ... page limit` error before
reading the address list. A valid trace in the ABI still has one address per page.

```text
cargo +1.98.1 test --locked -p riptide-mem --test replay
running 8 tests
test null_page_scatter_unmaps_without_materialising_a_page_list ... ok
test scatter_cap_boundary_is_not_a_cap_failure ... ok
test scatter_over_the_page_limit_is_named_before_the_address_list ... ok
test result: ok. 8 passed; 0 failed
```

The boundary test uses `n=1048576` with a too-short addresses list: it reaches the
ordinary length error, proving the cap check does not reject the limit itself. The
over-cap test uses `1048577` and gets the named page-limit error before the length check.

Full crate tests and clippy are green. No other replay behavior changed.
