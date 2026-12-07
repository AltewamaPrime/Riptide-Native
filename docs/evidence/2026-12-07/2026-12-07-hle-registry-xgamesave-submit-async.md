command: python C:\Users\Usuario\AppData\Local\Temp\opencode\xgamesave_row_check_1408.py; python tools/citation-check.py; python tools/citation-check.py --path docs/hle/README.md; python tools/anchor-check.py; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict; python tools/payload-guard.py --diff-from upstream/master; git diff --check
date: 2026-12-07
host: Microsoft Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the XGameSave row is 22/33 implemented and 11/33 stubs after slots 28/29, the slot note says only the async read slots remain missing, the row citations point at 661/665-699 and 32-37/38-43, the slot parser reports the row matches the source vtable, and citation, anchor, evidence-index, evidence-check, payload-guard and git diff checks pass; no .rs file changed
title: Update the XGameSave HLE row after the submit-async slots (#1408, claim #1409)

# Update the XGameSave HLE row after the submit-async slots (#1408, claim #1409)

PR #1398 (merged as `e5b68d7`) implemented XGameSave slots 28/29
(`XGameSaveSubmitUpdateAsync`/`Result`) at
`crates/riptide-loader/src/hle/xgamesave.rs:694-695`. The row in
`docs/hle/README.md` still said `20/33` with slots 28-29 in the stub list, and
the slot note still grouped the submit slot with the missing async slots.

## Old and new rows

Old (`docs/hle/README.md`, before this change):

```text
| XGameSave | `RIPTIDE_XGAMESAVE` | `crates/riptide-loader/src/hle/xgamesave.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xgamesave.rs:609`; `VTABLE` at `crates/riptide-loader/src/hle/xgamesave.rs:613-647` | Class `{704C3F58-E629-4CC2-B197-30511B996FE2}` (`crates/riptide-loader/src/hle/xgamesave.rs:31-36`), IID `{1BFFF3AF-F14A-40A3-8E35-9ADA906593F9}` (`crates/riptide-loader/src/hle/xgamesave.rs:37-42`) | 33 | `20/33`: 0-7, 10, 13-14, 16-18, 20, 23-27 | `13/33`: 8-9, 11-12, 15, 19, 21-22, 28-32 (all `missing`) | off |
```

New:

```text
| XGameSave | `RIPTIDE_XGAMESAVE` | `crates/riptide-loader/src/hle/xgamesave.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xgamesave.rs:661`; `VTABLE` at `crates/riptide-loader/src/hle/xgamesave.rs:665-699` | Class `{704C3F58-E629-4CC2-B197-30511B996FE2}` (`crates/riptide-loader/src/hle/xgamesave.rs:32-37`), IID `{1BFFF3AF-F14A-40A3-8E35-9ADA906593F9}` (`crates/riptide-loader/src/hle/xgamesave.rs:38-43`) | 33 | `22/33`: 0-7, 10, 13-14, 16-18, 20, 23-29 | `11/33`: 8-9, 11-12, 15, 19, 21-22, 30-32 (all `missing`) | off |
```

The old note said:

```text
- XGameSave stubs are all `missing`: the async, delete, by-name, folder
  and quota slots the module leaves for a capture to name
  (`crates/riptide-loader/src/hle/xgamesave.rs:613-647`).
```

The new note says:

```text
- XGameSave stubs are all `missing`: only the async read slots remain
  missing, which the module leaves for a capture to name
  (`crates/riptide-loader/src/hle/xgamesave.rs:665-699`).
```

## Slot-by-slot derivation

The temporary parser reads the `VTABLE` entries in source order, classifies
`missing::<N>` as a missing stub and every other binding as implemented, then
compares the sets with the two README cells. The 33 entries:

```text
slot-by-slot from crates/riptide-loader/src/hle/xgamesave.rs:
  slot  0: query_interface          implemented
  slot  1: add_ref                  implemented
  slot  2: add_ref                  implemented
  slot  3: save_init                implemented
  slot  4: save_init_async          implemented
  slot  5: save_init_result         implemented
  slot  6: save_close_provider      implemented
  slot  7: save_quota               implemented
  slot  8: missing::<8>             missing
  slot  9: missing::<9>             missing
  slot 10: save_delete_container    implemented
  slot 11: missing::<11>            missing
  slot 12: missing::<12>            missing
  slot 13: save_container_info      implemented
  slot 14: save_enum_containers     implemented
  slot 15: missing::<15>            missing
  slot 16: save_create_container    implemented
  slot 17: save_close_container     implemented
  slot 18: save_enum_blobs          implemented
  slot 19: missing::<19>            missing
  slot 20: save_read_blobs          implemented
  slot 21: missing::<21>            missing
  slot 22: missing::<22>            missing
  slot 23: save_create_update       implemented
  slot 24: save_close_update        implemented
  slot 25: save_write               implemented
  slot 26: save_delete_blob         implemented
  slot 27: save_submit              implemented
  slot 28: save_submit_async        implemented
  slot 29: save_submit_result       implemented
  slot 30: missing::<30>            missing
  slot 31: missing::<31>            missing
  slot 32: missing::<32>            missing

source: 22/33 implemented; 11/33 stubs
  implemented: 0-7, 10, 13-14, 16-18, 20, 23-29
  stubs: 8-9, 11-12, 15, 19, 21-22, 30-32
  missing: 8-9, 11-12, 15, 19, 21-22, 30-32

README: 22/33, 0-7, 10, 13-14, 16-18, 20, 23-29
README: 11/33, 8-9, 11-12, 15, 19, 21-22, 30-32
README XGameSave row matches the source vtable
slot note says only the async read slots remain missing

citations:
  xgamesave.rs:661-661: pub const INTERFACES: &[(Guid, Guid, &Object)] = &[(XGAMESAVE_CLASS, XGAMESAVE_IID, &OBJECT)];
  xgamesave.rs:665-699: static VTABLE: Methods<33> = Methods([
    ... last line 699: ]);
  xgamesave.rs:32-37: const XGAMESAVE_CLASS: Guid = Guid::new(
    ... last line 37: );
  xgamesave.rs:38-43: const XGAMESAVE_IID: Guid = Guid::new(
    ... last line 43: );
citations resolve to the expected declarations
```

## Citations

The issue's `609` and `613-647` anchors were the values when the row was last
updated at `e8f685a2`. `42ce8edb` (the #1392 mtime fix) added
`use std::time::UNIX_EPOCH;` and the `modified_seconds` helper, plus the
`blob_files`/`emit_container` changes, moving `INTERFACES`/`VTABLE` to
625/629-663 and the class/IID to 32-37/38-43. `86ca6dba` (#1398) added the
submit handlers above `INTERFACES`, moving them to 661/665-699; the GUIDs
stayed at 32-37/38-43.

| Revision | `INTERFACES` | `VTABLE` | Class GUID | IID |
|---|---:|---:|---:|---:|
| `e8f685a2` | 609 | 613-647 | 31-36 | 37-42 |
| `42ce8edb` | 625 | 629-663 | 32-37 | 38-43 |
| `86ca6dba` | 661 | 665-699 | 32-37 | 38-43 |

| Reference | Old | New | Current source |
|---|---|---|---|
| XGameSave `INTERFACES` | `xgamesave.rs:609` | `xgamesave.rs:661` | `xgamesave.rs:661` |
| XGameSave `VTABLE` | `xgamesave.rs:613-647` | `xgamesave.rs:665-699` | `xgamesave.rs:665-699` |
| XGameSave class GUID | `xgamesave.rs:31-36` | `xgamesave.rs:32-37` | `xgamesave.rs:32-37` |
| XGameSave IID | `xgamesave.rs:37-42` | `xgamesave.rs:38-43` | `xgamesave.rs:38-43` |

## Gates

```text
$ python tools/citation-check.py
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/citation-check.py --path docs/hle/README.md
citation-check: checked 42 citation(s) in 1 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 451 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 383 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ git diff --check
(exit 0)
```

## Scope

Changed:

- `docs/hle/README.md` (the XGameSave row and its slot note)
- `docs/evidence/2026-12-07/2026-12-07-hle-registry-xgamesave-submit-async.md`
  (this file)
- `docs/evidence/INDEX.md` (regenerated)

No `.rs` file changed, no other provider row changed, no gate default changed,
and no game data, title launch or GPU workload was used.
