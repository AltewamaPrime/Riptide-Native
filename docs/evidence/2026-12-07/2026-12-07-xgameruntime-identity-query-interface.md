command: cargo test --locked -p riptide-loader hle::xgameruntime
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: Slot 0 of the XSystem, Analytics and XGame identity objects now answers IID_IUNKNOWN and the object's own class or interface ids with S_OK and out == object, clears out and returns E_NOINTERFACE for an unknown IID, and keeps E_POINTER / E_INVALIDARG for a null out / iid; the red tests failed on E_NOTIMPL and the loader suite, fmt, clippy, citation, anchor, payload-guard and evidence checks pass
title: Answer QueryInterface on the xgameruntime identity objects (#1249, claim #1395)

# Answer QueryInterface on the xgameruntime identity objects (#1249, claim #1395)

Slot 0 of the `XSystem`, `Analytics` and `XGame` vtables was
`missing::<0>`, which returned `E_NOTIMPL`
(`crates/riptide-loader/src/hle/xgameruntime.rs`). The three identity objects
now share one `identity_query_interface` with the `xnetwork` shape:

- It refuses a null `out` with `E_POINTER`.
- It clears `out` before any refusal.
- It refuses a null `iid` with `E_INVALIDARG`, leaving `out` null.
- It accepts `IID_IUNKNOWN` and the object's own class or interface ids with
  `S_OK` and `out == object`. A static vtable cannot carry per-object data
  through its function pointer, so the shared function selects the accepted
  ids by matching the object pointer against `IDENTITY_INTERFACES`.
- It returns `E_NOINTERFACE` for anything else.

The accepted ids are:

| Object | Accepted besides `IID_IUNKNOWN` |
| --- | --- |
| `XSYSTEM_OBJECT` | `XSYSTEM_PROVIDER`, `XSYSTEM_SANDBOX_IID`, `XSYSTEM_IID_2` |
| `ANALYTICS_OBJECT` | `ANALYTICS_PROVIDER` |
| `XGAME_OBJECT` | `XGAME_PROVIDER`, `XGAME_TITLE_IID` |

`IDENTITY_INTERFACES` and every provider table are unchanged. Only slot 0 of
the three identity vtables points at the new function; slots 1 and 2 stay
`add_ref` and every other slot is untouched.

## Red first

The three tests were written before the implementation. The shared function
did not exist and slot 0 was still `missing::<0>`, so each test failed on
`E_NOTIMPL` (`-2147467263` = `0x80004001`):

```text
$ cargo test --locked -p riptide-loader hle::xgameruntime
running 15 tests
test hle::xgameruntime::tests::the_identity_objects_answer_their_own_ids_and_iunknown ... FAILED
test hle::xgameruntime::tests::the_identity_query_interface_refuses_a_null_out_or_iid ... FAILED
test hle::xgameruntime::tests::the_identity_objects_refuse_an_unknown_interface_and_clear_out ... FAILED

thread 'hle::xgameruntime::tests::the_identity_objects_answer_their_own_ids_and_iunknown' (41968) panicked at crates\riptide-loader\src\hle\xgameruntime.rs:796:17:
assertion `left == right` failed: e349bd1a-fc20-4e40-b99c-4178cc6b409f
  left: -2147467263
 right: 0

thread 'hle::xgameruntime::tests::the_identity_query_interface_refuses_a_null_out_or_iid' (38760) panicked at crates\riptide-loader\src\hle\xgameruntime.rs:816:9:
assertion `left == right` failed
  left: -2147467263
 right: -2147467261

thread 'hle::xgameruntime::tests::the_identity_objects_refuse_an_unknown_interface_and_clear_out' (35900) panicked at crates\riptide-loader\src\hle\xgameruntime.rs:808:13:
assertion `left == right` failed
  left: -2147467263
 right: -2147467262

test result: FAILED. 12 passed; 3 failed; 0 ignored; 0 measured; 407 filtered out; finished in 0.00s
error: test failed, to rerun pass `-p riptide-loader --lib`
```

The first failure names `XSYSTEM_SANDBOX_IID` (`e349bd1a-fc20-4e40-b99c-4178cc6b409f`),
so the accept case, not a setup error, was the failing assertion. The other two
show `E_NOTIMPL` where the tests expect `E_POINTER` and `E_NOINTERFACE`.

## Passing run

After the implementation, the same filter reports all 15 tests passing:

```text
$ cargo test --locked -p riptide-loader hle::xgameruntime
running 15 tests
test hle::xgameruntime::tests::a_short_sandbox_buffer_is_refused ... ok
test hle::xgameruntime::tests::initialization_succeeds ... ok
test hle::xgameruntime::tests::the_console_and_device_ids_are_the_reference_offline_values ... ok
test hle::xgameruntime::tests::the_identity_objects_refuse_an_unknown_interface_and_clear_out ... ok
test hle::xgameruntime::tests::the_identity_providers_are_returned ... ok
test hle::xgameruntime::tests::all_six_resolved_exports_have_claims ... ok
test hle::xgameruntime::tests::the_identity_query_interface_refuses_a_null_out_or_iid ... ok
test hle::xgameruntime::tests::the_analytics_object_returns_a_ninety_byte_record ... ok
test hle::xgameruntime::tests::the_interface_id_has_the_console_layout ... ok
test hle::xgameruntime::tests::an_unimplemented_area_clears_its_out_pointer_and_fails ... ok
test hle::xgameruntime::tests::the_sandbox_id_is_the_retail_default ... ok
test hle::xgameruntime::tests::the_system_provider_returns_the_sandbox_object ... ok
test hle::xgameruntime::tests::the_package_config_gives_the_title_id_family_and_os ... ok
test hle::xgameruntime::tests::the_task_queue_provider_is_returned ... ok
test hle::xgameruntime::tests::the_identity_objects_answer_their_own_ids_and_iunknown ... ok

test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 407 filtered out; finished in 0.00s
```

The accept test drives slot 0 of each object through `method(object, 0)` and
checks every accepted id plus `IID_IUNKNOWN`. The refuse test starts `out` at a
dangling pointer and checks `E_NOINTERFACE` with `out` null. The null test
checks `E_POINTER` for a null `out` and `E_INVALIDARG` for a null `iid` with
`out` cleared.

## Gates

```text
$ cargo test --locked -p riptide-loader
test result: ok. 422 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.25s
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

$ cargo fmt --all -- --check
(exit 0)

$ cargo clippy --locked -p riptide-loader --all-targets -- -D warnings
Finished `dev` profile [unoptimized + debuginfo] target(s) in 8.53s

$ python tools/citation-check.py
citation-check: checked 447 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 444 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)
```

The index and evidence header checks:

```text
$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale
```

## Scope

Changed:

- `crates/riptide-loader/src/hle/xgameruntime.rs` (the shared
  `identity_query_interface`, its three constants, slot 0 of the three
  identity vtables and three tests; no provider table, no other slot and no
  loader ABI change)
- `docs/evidence/2026-12-07/2026-12-07-xgameruntime-identity-query-interface.md`
  (this file)
- `docs/evidence/INDEX.md` (regenerated)

No game data and no GPU workload were used. Tests use synthetic ids only.
