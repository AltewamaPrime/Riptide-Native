command: CARGO_HOME=$HOME/.cache/riptide-native/cargo RUSTUP_HOME=$HOME/.cache/riptide-native/rustup cargo +1.98.1 test --locked -p riptide-mem && cargo +1.98.1 run --locked -p riptide-mem --example budget_sweep
date: 2026-12-02
host: WSL Kali Linux; cargo 1.98.1 pinned; no title, no GPU
result: every BudgetResource rejects the next unit by name with unchanged usage; Directory::build charges MAX_PAGE_INDEX; write_to is accounting-neutral; the sweep's doubled cap accepts at least as much; 52 mem tests pass.

# LowMemory budget conformance (#244)

The new test is `crates/riptide-mem/tests/conformance.rs`; the new example is
`crates/riptide-mem/examples/budget_sweep.rs`. No production code changed.

## What is covered

| resource | rejection path | proof |
|---|---|---|
| physical pages | `allocate_physical` | request over the cap returns `BudgetExceeded { resource: PhysicalPages }`; `usage()` unchanged |
| alias pages | `map`/`alias` | only duplicate mappings are charged; a replacement that would add a duplicate is refused; `usage()` unchanged |
| staging bytes | `reserve_staging` | the table-driven counter test rejects at the cap and leaves usage unchanged |
| shader directory entries | `reserve_directory_entries` | the same counter test; `Directory::build` charges `MAX_PAGE_INDEX` and a failed build leaves usage unchanged |
| directory streaming | `Directory::write_to` | writes all `MAX_PAGE_INDEX * 8` bytes without increasing the directory charge |

The existing randomized budget property test still covers random
allocate/release/map/unmap sequences, the accounting identity, and the
`in_use <= cap` invariant.

## Sweep: cap and doubled cap

```text
physical: cap=16 max=16; doubled_cap=32 max=32
alias: cap=16 max=16; doubled_cap=32 max=32
staging: cap=64 max=64; doubled_cap=128 max=128
directory: cap=64 max=64; doubled_cap=128 max=128
```

The sweep is deterministic and has no timing. It asserts that the doubled cap
never accepts fewer requests than the original cap.

## Tests

```text
cargo +1.98.1 test --locked -p riptide-mem
passed=52 failed=0 ignored=0
```

New conformance test alone:

```text
test counter_resources_reject_the_next_unit_atomically ... ok
test physical_pages_reject_the_next_page_atomically ... ok
test alias_pages_charge_only_duplicates_and_reject_atomically ... ok
test directory_build_charges_all_entries_and_write_to_is_accounting_neutral ... ok
test result: ok. 4 passed; 0 failed; 0 ignored
```

`cargo +1.98.1 clippy --locked -p riptide-mem --all-targets -- -D warnings`
and `cargo +1.98.1 fmt --all -- --check` are clean.

## Scope

Test-only plus one example. No title, GPU, network, cap change or game data.
