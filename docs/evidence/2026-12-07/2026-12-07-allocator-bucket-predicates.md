command: cargo test --locked -p riptide-loader hle::resource_container; cargo test --locked -p riptide-loader; cargo fmt --all -- --check; cargo clippy --locked -p riptide-loader --all-targets -- -D warnings; python tools/citation-check.py; python tools/anchor-check.py; python tools/payload-guard.py --diff-from upstream/master; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; git diff --check
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080, AMD Radeon(TM) Graphics; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the corrected span-based allocator bucket predicates pass 21 focused tests and 453 crate tests after a red-first compile failure on the missing span API; fmt, clippy, citation, anchor, payload-guard, evidence-index and evidence-check pass; run.rs and the guard wiring are untouched
title: Allocator bucket-node predicates (#1381 part 1, claim #1412)

# Allocator bucket-node predicates (#1381 part 1, claim #1412)

Part 1 of #1381, prepared under claim #1412. The change adds the pure
predicates for the allocator bucket guard to
`crates/riptide-loader/src/hle/resource_container.rs` and pins them with
synthetic unit tests. It does not touch
`crates/riptide-loader/examples/run.rs` and does not wire the guard, because
PR #1300 is active on that file. Part 2 stays open.

## Why the span rule

The issue body's first proposal read the page word at
`[node+0x10] & ~0xfff`. Issue #1381 comments 2 and 3 correct that: a live
guard with the page-word read logged `span=0xdf947d450 page=0x0` for three
healthy nodes, so the page-word check classifies every real node as foreign.
The corrected rule uses the allocator's own span:

- `span = [node+0x10]`, a 0x20-byte object;
- `[span] == [span+8] == u64::MAX` while the span is active;
- `[span+0x18]` is the data page base `P`, page aligned;
- the SBA magic `0x5fc0` is in the low 16 bits of the word at `P`;
- `node - P < 0x1000`.

The low-16-bit comparison matters because real page headers carry flags above
the magic. The observed headers are `0x1e82003e5fc0`, `0x390800025fc0` and
`0x398800095fc0`
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:2636-2638,5360`),
and `crates/riptide-loader/src/hle/copy_size.rs:19,55` already types the
magic as `u16` and compares the header's low 16 bits. The predicate reuses
`copy_size::SBA_MAGIC`, so the two paths cannot drift.

The real geometry used by the tests is the one from the issue comment:
node `0xdf947f010`, span `0xdf947d450`, page base `0xdf947f000`, delta `0x10`,
links `0xdf947e465`/`0xdf947e464`, and the flagged page word
`0x1e82003e5fc0`.

## Predicates

| Predicate | Contract |
|---|---|
| `bucket_class(size)` | `size >> 4`, clamped to `0x3f` |
| `bucket_is_set(mask, class)` | the class bit in the table's 64-bit bucket mask; class 64 and above is never set |
| `bucket_slot(table, class)` | `[table + 8 + 8*class]`, past the mask word; out-of-range classes clamp like `bucket_class` |
| `ArenaSpan` | the observed `[node+0x10]` span: address, `[span]`, `[span+8]`, `[span+0x18]` page base and the page word |
| `arena_page_base(pointer)` | `pointer & !0xfff` |
| `is_arena_page(page_base, page_word)` | page-aligned and the page word's low 16 bits carry `0x5fc0` |
| `is_active_span(node, span)` | span address set, both span markers `u64::MAX`, page valid, `node` inside the page |
| `is_arena_link(link, begin, end)` | the region is usable and `link` is null or inside it |
| `is_valid_bucket_node(...)` | node, span and page base inside the arena; active span; masked node links null or inside the arena |

The observed span fields and the region bounds are parameters, so the
predicates read no process memory and need no loader state. The caller must
establish readability before calling, because a zero or host-pointer span
cannot be dereferenced by a pure predicate.

## Test cases

- The real pool node with an active span and a flagged `0x5fc0` page passes.
- A page word without the low-16 magic fails.
- Either inactive span marker (a marker is not `u64::MAX`) fails.
- A host-pointer span or a zero span fails; a zero span address fails even
  when the rest of the span is active.
- A span page outside the arena or not 4 KiB aligned fails.
- A node below the page base or at least one page past it fails; a node at
  page offset `0xff0` passes.
- A node inside its page but outside the arena fails, and a page base that
  contains the node but lies outside the arena fails.
- A link below `begin` or at or past `end` fails; a link exactly at `begin`
  passes.
- A tagged null link (`0x7`/`0xf`) passes; a tagged link whose masked value is
  outside the region fails.
- An unset region (`begin == 0`) or an empty region (`end <= begin`) fails.
- The class clamps at `0x3f` for `0x400`, `0x3f8` and `u64::MAX`; the slot
  clamps for class 64.
- The signature word is read at the 4 KiB page base.

## Red first

The corrected tests were added before the span API. The focused command failed
to compile with 22 errors: missing `ArenaSpan`, `SPAN_ACTIVE_MARKER` and
`is_arena_page`, plus the old seven-argument `is_valid_bucket_node` signature.
The full log was captured with `Tee-Object` and filtered with
`Select-String -Pattern '^error\[E[0-9]+\]|^error: could not compile'`. The
review follow-up added the node/region and second-marker isolation cases
after green; they pin checks that already existed and did not change the
production code.

```text
$ cargo test --locked -p riptide-loader hle::resource_container
   Compiling riptide-loader v0.0.0
error[E0425]: cannot find type `ArenaSpan` in this scope
error[E0422]: cannot find struct, variant or union type `ArenaSpan` in this scope
error[E0425]: cannot find value `SPAN_ACTIVE_MARKER` in this scope
error[E0061]: this function takes 7 arguments but 6 arguments were supplied
error[E0425]: cannot find function `is_arena_page` in this scope
...
error: could not compile `riptide-loader` (lib test) due to 22 previous errors
```

## Green

```text
$ cargo test --locked -p riptide-loader hle::resource_container
running 21 tests
test hle::resource_container::tests::a_bucket_head_is_not_a_data_node ... ok
test hle::resource_container::tests::a_host_pointer_span_is_foreign ... ok
test hle::resource_container::tests::a_link_at_the_region_begin_is_valid ... ok
test hle::resource_container::tests::a_link_outside_the_arena_region_is_foreign ... ok
test hle::resource_container::tests::a_node_outside_the_arena_region_is_foreign ... ok
test hle::resource_container::tests::a_node_outside_the_span_page_is_foreign ... ok
test hle::resource_container::tests::a_null_link_is_a_terminator_inside_a_region ... ok
test hle::resource_container::tests::a_page_without_the_arena_magic_is_foreign ... ok
test hle::resource_container::tests::a_pool_node_with_an_active_span_on_a_signed_page_is_valid ... ok
test hle::resource_container::tests::a_span_page_outside_the_arena_region_is_foreign ... ok
test hle::resource_container::tests::a_zero_span_is_foreign ... ok
test hle::resource_container::tests::an_empty_region_is_foreign ... ok
test hle::resource_container::tests::an_unaligned_span_page_is_foreign ... ok
test hle::resource_container::tests::bucket_slot_starts_after_the_mask_word ... ok
test hle::resource_container::tests::either_inactive_span_marker_is_foreign ... ok
test hle::resource_container::tests::only_the_resource_vtables_are_classified ... ok
test hle::resource_container::tests::tagged_null_links_are_valid ... ok
test hle::resource_container::tests::the_arena_word_is_read_at_the_page_base ... ok
test hle::resource_container::tests::the_bucket_mask_names_only_live_classes ... ok
test hle::resource_container::tests::the_class_shifts_by_four_bits_and_clamps_at_the_last_bucket ... ok
test hle::resource_container::tests::the_page_check_keeps_the_header_flags ... ok

test result: ok. 21 passed; 0 failed; 0 ignored; 0 measured; 428 filtered out; finished in 0.00s
```

```text
$ cargo test --locked -p riptide-loader
running 449 tests
...
test result: ok. 449 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.27s

running 3 tests (tests\static_tls.rs)
...
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s

running 1 test (examples\run.rs)
test windows_impl::tests::readable_len_stops_at_an_uncommitted_page ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
```

## Gates

```text
$ cargo fmt --all -- --check
(exit 0, no output)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.65s

$ python tools/citation-check.py
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 453 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 385 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ git diff --check
(exit 0, no output)
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/resource_container.rs` (the span and page
  predicates, their constants, and 19 new unit tests, 21 in the focused
  module)
- `docs/evidence/2026-12-07/2026-12-07-allocator-bucket-predicates.md`
  (this file)
- `docs/evidence/INDEX.md` (regenerated)

Not changed: `crates/riptide-loader/examples/run.rs`, any guard wiring, any
other loader source, game data, `AGENTS.md` and `.workspace`. No title launch
and no GPU workload were used.

## Part 2 blocker

The guard wiring in `crates/riptide-loader/examples/run.rs`
(`ERASE_BUCKET_GUARD`, the forced-foreign node and the 200 s live run) stays
out of this change while PR #1300 is active on that file. Part 1 is the
offline-testable half; part 2 remains open under #1381. The wiring must also
read the span and page crash-safely and install the check before the unlink
call at `0x538d433`.
