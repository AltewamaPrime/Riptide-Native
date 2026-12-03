command: cargo +1.98.1 test --locked -p riptide-verify --test verify intrinsics_inventory_is_empty_for_clean_fixtures_and_aggregates_console_calls -- --nocapture && cargo +1.98.1 run --locked -p riptide-verify --example intrinsics -- crates/riptide-verify/tests/fixtures/f16
date: 2026-12-03
host: WSL Kali Linux; cargo 1.98.1 pinned; no GPU, no title, no game data
result: the synthetic console call aggregates as xbox.TestOp total=2 shaders=1 signature=i32,i32,i32 calls=2 example=xbox.dxbc; a corrupt file is skipped; two scans are byte-identical; the DXC f16 fixture directory produces an empty table with skipped: 0.

# Console-intrinsic inventory (#322)

`crates/riptide-verify/src/intrinsics.rs` scans a directory of `*.dxbc`/`*.bin`
containers, calls the existing `calls()` API, keeps `CallClass::Xbox` sites with
`count > 0`, and aggregates by symbol and argument signature. The example prints TSV or
`--json`; corrupt containers are listed as skipped, not fatal.

## Synthetic aggregation

```text
cargo +1.98.1 test --locked -p riptide-verify --test verify intrinsics_inventory_is_empty_for_clean_fixtures_and_aggregates_console_calls -- --nocapture
symbol	total	shaders	signature	calls	example
xbox.TestOp	2	1	i32,i32,i32	2	xbox.dxbc
skipped	bad.dxbc	ContainerMagic: Invalid DXBC layout at byte 0x0.
skipped: 1
```

The test also checks byte-identical TSV and JSON across two scans. The first scan has a
valid clean control (no console calls) plus the corrupt file; after adding the synthetic
module it has exactly one symbol and one signature.

## DXC fixture directory

```text
cargo +1.98.1 run --locked -p riptide-verify --example intrinsics -- crates/riptide-verify/tests/fixtures/f16
symbol	total	shaders	signature	calls	example
skipped: 0
```

No `xbox.*` calls: the table is empty and no file is silently dropped.

## Tests

```text
cargo +1.98.1 test --locked -p riptide-verify
passed=15 failed=0 ignored=1
```

`clippy -p riptide-verify --all-targets -D warnings` and `fmt --check` are clean.

## Scope

`riptide-verify` aggregation module, example and tests. No loader, renderer, GPU, title
or game data.
