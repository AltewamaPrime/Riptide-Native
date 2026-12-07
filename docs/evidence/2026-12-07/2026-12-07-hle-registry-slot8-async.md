command: python tools/citation-check.py; python tools/citation-check.py --path docs/hle/README.md; python tools/anchor-check.py; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; python tools/payload-guard.py --diff-from upstream/master; git diff --check
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the XNetworking row and slot note match the post-#1370 xnetwork.rs (INTERFACES at 248, VTABLE at 250-272, slot 8 async, slots 9-14 net_fail, hint at 167-192), and citation, anchor, evidence-index, evidence-check, payload-guard and git diff checks pass; no .rs file changed
title: Update the HLE registry for the async XNetworking slot 8 (#1375, claim #1377)

# Update the HLE registry for the async XNetworking slot 8 (#1375, claim #1377)

PR #1370 (merged as `8045cf2`, commit `6eef4c8`) changed XNetworking slot 8
from the synchronous `net_fail` to the async `net_security_async`. The change
shifted `xnetwork.rs`, so the XNetworking row and its slot note in
`docs/hle/README.md` were stale.

## Old and new row

Old (`docs/hle/README.md`, before this change):

```text
| XNetworking | `RIPTIDE_XNETWORKING` | `crates/riptide-loader/src/hle/xnetwork.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xnetwork.rs:226`; `VTABLE` at `crates/riptide-loader/src/hle/xnetwork.rs:228-250` | Class `{37E56907-2F10-41E8-B72F-36EDB185331A}` (`crates/riptide-loader/src/hle/xnetwork.rs:20-25`), IID `{BF2346B2-39AF-4658-B5EA-44713C7E83B3}` (`crates/riptide-loader/src/hle/xnetwork.rs:26-31`) | 21 | `7/21`: 0-5, 15 | `14/21`: 6-14, 16-20 (7 `missing`, 7 fixed `ERROR_NETWORK_UNREACHABLE`) | off |
```

New:

```text
| XNetworking | `RIPTIDE_XNETWORKING` | `crates/riptide-loader/src/hle/xnetwork.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xnetwork.rs:248`; `VTABLE` at `crates/riptide-loader/src/hle/xnetwork.rs:250-272` | Class `{37E56907-2F10-41E8-B72F-36EDB185331A}` (`crates/riptide-loader/src/hle/xnetwork.rs:20-25`), IID `{BF2346B2-39AF-4658-B5EA-44713C7E83B3}` (`crates/riptide-loader/src/hle/xnetwork.rs:26-31`) | 21 | `7/21`: 0-5, 15 | `14/21`: 6-14, 16-20 (7 `missing`, 6 fixed `ERROR_NETWORK_UNREACHABLE`, slot 8 async) | off |
```

## Citations

| Reference | Old | New | Current source |
|---|---|---|---|
| `INTERFACES` | `xnetwork.rs:226` | `xnetwork.rs:248` | `xnetwork.rs:248` |
| `VTABLE` | `xnetwork.rs:228-250` | `xnetwork.rs:250-272` | `xnetwork.rs:250-272` |
| slot note hint | `xnetwork.rs:145-170` | `xnetwork.rs:167-192` | `xnetwork.rs:167-192` |
| class GUID | `xnetwork.rs:20-25` | unchanged | `xnetwork.rs:20-25` |
| IID | `xnetwork.rs:26-31` | unchanged | `xnetwork.rs:26-31` |

Slot 8 is bound at `crates/riptide-loader/src/hle/xnetwork.rs:259`. The wrapper
at `crates/riptide-loader/src/hle/xnetwork.rs:149-165` calls
`xasync::finished(block, &SECURITY_ID, E_NETWORK_UNREACHABLE)`, so begin returns
`S_OK` for a valid block and `XAsyncGetStatus` reports
`E_NETWORK_UNREACHABLE`; a null block returns `E_INVALIDARG`. Slots 9-14 still
bind `net_fail` at `crates/riptide-loader/src/hle/xnetwork.rs:260-265`, and slot
15 is the connectivity hint at `crates/riptide-loader/src/hle/xnetwork.rs:266`
and `crates/riptide-loader/src/hle/xnetwork.rs:167-192`. The behaviour and the
binding are pinned by
`hle::xnetwork::tests::the_security_query_async_begins_then_reports_unreachable`
and
`hle::xnetwork::tests::the_vtable_keeps_slot_8_async_and_slots_9_to_15_unchanged`
(`crates/riptide-loader/src/hle/xnetwork.rs:360-386`); the #1370 evidence file
records the 9-test pass.

## Slot note

Old:

```text
- XNetworking slots 8-14 are the deliberate offline failure path (`net_fail`,
  `ERROR_NETWORK_UNREACHABLE`); slots 6-7 and 16-20 are `missing`. Slot 15 is
  the connectivity hint (`crates/riptide-loader/src/hle/xnetwork.rs:145-170`).
```

New:

```text
- XNetworking slot 8 is the async security query (`net_security_async`,
  `crates/riptide-loader/src/hle/xnetwork.rs:149-165`): begin returns `S_OK`
  and `XAsyncGetStatus` reports `E_NETWORK_UNREACHABLE` (a null block is
  `E_INVALIDARG`). Slots 9-14 are the synchronous `net_fail` path
  (`ERROR_NETWORK_UNREACHABLE`, `crates/riptide-loader/src/hle/xnetwork.rs:133-143`);
  slots 6-7 and 16-20 are `missing`. Slot 15 is the connectivity hint
  (`crates/riptide-loader/src/hle/xnetwork.rs:167-192`).
```

## Gates

```text
$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/citation-check.py --path docs/hle/README.md
citation-check: checked 41 citation(s) in 1 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 438 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 370 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ git diff --check
(exit 0)
```

## Scope

Changed:

- `docs/hle/README.md` (the XNetworking row, slot note and hint citation)
- `docs/evidence/2026-12-07/2026-12-07-hle-registry-slot8-async.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No `.rs` file changed, no other provider row changed, and no game data or GPU
workload was used.
