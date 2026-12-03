command: cargo +1.98.1 test --locked -p riptide-mem --test page_table duplicate_physical_pages_are_rejected_atomically
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: free_physical now rejects a repeated page ID with DuplicatePhysicalPage before mutating state; usage and both physical refcounts stay unchanged, while unique frees still succeed.

# Duplicate page IDs in `free_physical` (#318)

## Before

A small standalone caller on the pre-fix tree:

```text
allocate_physical(1) -> [p]
free_physical(&[p, p]) -> Ok(())
usage.physical_pages.in_use -> 0
```

The second `HashMap::remove` returned `None` and was silently ignored. A caller could
therefore pass a malformed duplicate list and still get success, with no name for the
bad input.

## After

`free_physical` pre-scans with a `HashSet<PageNumber>` and returns
`MemError::DuplicatePhysicalPage(p)` before any removal. The existing unique-free path
is unchanged.

```text
cargo +1.98.1 test --locked -p riptide-mem --test page_table duplicate_physical_pages_are_rejected_atomically
test duplicate_physical_pages_are_rejected_atomically ... ok
test result: ok. 20 passed; 0 failed; 0 ignored
```

The new assertion also checks that `usage()` and both physical refcounts are unchanged
after the rejected call, then frees the two unique pages normally.

Full crate:

```text
cargo +1.98.1 test --locked -p riptide-mem
passed=65 failed=0 ignored=0
```

`cargo +1.98.1 clippy --locked -p riptide-mem --all-targets -- -D warnings` and
`cargo +1.98.1 fmt --all -- --check` are clean.

## Scope

`riptide-mem` API error and free path plus one page-table test. No allocation,
mapping, budget, replay, loader or GPU change.
