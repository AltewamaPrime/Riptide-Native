command: python tools/citation-check.py; python tools/citation-check.py --path docs/hle/README.md; python tools/anchor-check.py; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; python tools/payload-guard.py --diff-from upstream/master; git diff --check; python C:\Users\Usuario\AppData\Local\Temp\opencode\hle_rows_check.py
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080, AMD Radeon(TM) Graphics; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the XGameSave row is 20/33 implemented and 13/33 stubs after slot 20, the XUser row is 23/50 implemented and 27/50 stubs after slots 21/22, the XNetworking row is 9/21 implemented and 12/21 stubs after slots 16/17, the XUser INTERFACES/GAMERTAG_VTABLE/VTABLE citations point at 659-662/664-669/671-722, the XNetworking INTERFACES/VTABLE citations point at 285/287-309, the slot notes match, the slot parser reports the README rows match the source vtables, and citation, anchor, evidence-index, evidence-check, payload-guard and git diff checks pass; no .rs file changed
title: Refresh the XGameSave, XUser and XNetworking HLE rows (#1383, claim #1384)

# Refresh the XGameSave, XUser and XNetworking HLE rows (#1383, claim #1384)

PR #1376 (merged as `47843f2`) implemented XGameSave slot 20
(`XGameSaveReadBlobData`) in `crates/riptide-loader/src/hle/xgamesave.rs`.
PR #1378 (merged as `f441e51`) implemented XUser slots 21/22
(`XUserResolvePrivilegeWithUiAsync`/`...Result`) in
`crates/riptide-loader/src/hle/xuser.rs`. PR #1387 (merged as `d9d0eda`)
implemented XNetworking slots 16/17
(`RegisterConnectivityHintChanged`/`UnregisterConnectivityHintChanged`) in
`crates/riptide-loader/src/hle/xnetwork.rs`. All three changes left the rows in
`docs/hle/README.md` stale, and the XUser and XNetworking changes moved the
vtable constants.

## Old and new rows

Old (`docs/hle/README.md`, before this change):

```text
| XUser | `RIPTIDE_XUSER` | `crates/riptide-loader/src/hle/xuser.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xuser.rs:614-617`; `VTABLE` at `crates/riptide-loader/src/hle/xuser.rs:626-677`; `GAMERTAG_VTABLE` at `crates/riptide-loader/src/hle/xuser.rs:619-624` | Class `{01ACD177-91F9-4763-A38E-CCBB55CE32E0}` (`crates/riptide-loader/src/hle/xuser.rs:28-33`), answered as both provider and IID; gamertag face `{CEF4FAC0-7676-4A94-A119-4C43F9EB5B74}` (`crates/riptide-loader/src/hle/xuser.rs:34-39`) | 50 main + 4 gamertag | main `21/50`: 0-14, 19-20, 33-34, 42, 47; gamertag `4/4`: 0-3 | main `29/50`: 15-18, 21-32, 35-41, 43-46, 48-49 (9 `missing`, 20 fixed `E_FAIL`); gamertag `0/4` | off |
| XGameSave | `RIPTIDE_XGAMESAVE` | `crates/riptide-loader/src/hle/xgamesave.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xgamesave.rs:609`; `VTABLE` at `crates/riptide-loader/src/hle/xgamesave.rs:613-647` | Class `{704C3F58-E629-4CC2-B197-30511B996FE2}` (`crates/riptide-loader/src/hle/xgamesave.rs:31-36`), IID `{1BFFF3AF-F14A-40A3-8E35-9ADA906593F9}` (`crates/riptide-loader/src/hle/xgamesave.rs:37-42`) | 33 | `19/33`: 0-7, 10, 13-14, 16-18, 23-27 | `14/33`: 8-9, 11-12, 15, 19-22, 28-32 (all `missing`) | off |
| XNetworking | `RIPTIDE_XNETWORKING` | `crates/riptide-loader/src/hle/xnetwork.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xnetwork.rs:248`; `VTABLE` at `crates/riptide-loader/src/hle/xnetwork.rs:250-272` | Class `{37E56907-2F10-41E8-B72F-36EDB185331A}` (`crates/riptide-loader/src/hle/xnetwork.rs:20-25`), IID `{BF2346B2-39AF-4658-B5EA-44713C7E83B3}` (`crates/riptide-loader/src/hle/xnetwork.rs:26-31`) | 21 | `7/21`: 0-5, 15 | `14/21`: 6-14, 16-20 (7 `missing`, 6 fixed `ERROR_NETWORK_UNREACHABLE`, slot 8 async) | off |
```

New:

```text
| XUser | `RIPTIDE_XUSER` | `crates/riptide-loader/src/hle/xuser.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xuser.rs:659-662`; `VTABLE` at `crates/riptide-loader/src/hle/xuser.rs:671-722`; `GAMERTAG_VTABLE` at `crates/riptide-loader/src/hle/xuser.rs:664-669` | Class `{01ACD177-91F9-4763-A38E-CCBB55CE32E0}` (`crates/riptide-loader/src/hle/xuser.rs:28-33`), answered as both provider and IID; gamertag face `{CEF4FAC0-7676-4A94-A119-4C43F9EB5B74}` (`crates/riptide-loader/src/hle/xuser.rs:34-39`) | 50 main + 4 gamertag | main `23/50`: 0-14, 19-22, 33-34, 42, 47; gamertag `4/4`: 0-3 | main `27/50`: 15-18, 23-32, 35-41, 43-46, 48-49 (7 `missing`, 20 fixed `E_FAIL`); gamertag `0/4` | off |
| XGameSave | `RIPTIDE_XGAMESAVE` | `crates/riptide-loader/src/hle/xgamesave.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xgamesave.rs:609`; `VTABLE` at `crates/riptide-loader/src/hle/xgamesave.rs:613-647` | Class `{704C3F58-E629-4CC2-B197-30511B996FE2}` (`crates/riptide-loader/src/hle/xgamesave.rs:31-36`), IID `{1BFFF3AF-F14A-40A3-8E35-9ADA906593F9}` (`crates/riptide-loader/src/hle/xgamesave.rs:37-42`) | 33 | `20/33`: 0-7, 10, 13-14, 16-18, 20, 23-27 | `13/33`: 8-9, 11-12, 15, 19, 21-22, 28-32 (all `missing`) | off |
| XNetworking | `RIPTIDE_XNETWORKING` | `crates/riptide-loader/src/hle/xnetwork.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xnetwork.rs:285`; `VTABLE` at `crates/riptide-loader/src/hle/xnetwork.rs:287-309` | Class `{37E56907-2F10-41E8-B72F-36EDB185331A}` (`crates/riptide-loader/src/hle/xnetwork.rs:20-25`), IID `{BF2346B2-39AF-4658-B5EA-44713C7E83B3}` (`crates/riptide-loader/src/hle/xnetwork.rs:26-31`) | 21 | `9/21`: 0-5, 15-17 | `12/21`: 6-7, 8-14, 18-20 (5 `missing`, 6 fixed `ERROR_NETWORK_UNREACHABLE`, slot 8 async) | off |
```

The XUser slot note's stub count changed from 9 to 7 `missing` slots and its
slot 0 citation moved to `crates/riptide-loader/src/hle/xuser.rs:641-651`. The
XGameSave slot note no longer calls the read slot a stub. The XNetworking slot
note now lists slots 16/17 as the connectivity-hint registration and leaves
slots 6-7 and 18-20 `missing`; slot 8 remains the async security query. No other
provider row changed.

## Citations

| Reference | Old | New | Current source |
|---|---|---|---|
| XUser `INTERFACES` | `xuser.rs:614-617` | `xuser.rs:659-662` | `xuser.rs:659-662` |
| XUser `GAMERTAG_VTABLE` | `xuser.rs:619-624` | `xuser.rs:664-669` | `xuser.rs:664-669` |
| XUser `VTABLE` | `xuser.rs:626-677` | `xuser.rs:671-722` | `xuser.rs:671-722` |
| XUser slot 0 note | `xuser.rs:596-606` | `xuser.rs:641-651` | `xuser.rs:641-651` |
| XGameSave `INTERFACES` | `xgamesave.rs:609` | unchanged | `xgamesave.rs:609` |
| XGameSave `VTABLE` | `xgamesave.rs:613-647` | unchanged | `xgamesave.rs:613-647` |
| XUser class GUID | `xuser.rs:28-33` | unchanged | `xuser.rs:28-33` |
| XUser gamertag IID | `xuser.rs:34-39` | unchanged | `xuser.rs:34-39` |
| XGameSave class GUID | `xgamesave.rs:31-36` | unchanged | `xgamesave.rs:31-36` |
| XGameSave IID | `xgamesave.rs:37-42` | unchanged | `xgamesave.rs:37-42` |
| XNetworking `INTERFACES` | `xnetwork.rs:248` | `xnetwork.rs:285` | `xnetwork.rs:285` |
| XNetworking `VTABLE` | `xnetwork.rs:250-272` | `xnetwork.rs:287-309` | `xnetwork.rs:287-309` |
| XNetworking class GUID | `xnetwork.rs:20-25` | unchanged | `xnetwork.rs:20-25` |
| XNetworking IID | `xnetwork.rs:26-31` | unchanged | `xnetwork.rs:26-31` |
| XNetworking slot 8 note | `xnetwork.rs:149-165` | unchanged | `xnetwork.rs:149-165` |
| XNetworking `net_fail` note | `xnetwork.rs:133-143` | unchanged | `xnetwork.rs:133-143` |
| XNetworking slot 15 note | `xnetwork.rs:167-192` | unchanged | `xnetwork.rs:167-192` |
| XNetworking slots 16/17 handlers | new | `xnetwork.rs:223-258` | `xnetwork.rs:223-258` |

Slot 20 is bound at `crates/riptide-loader/src/hle/xgamesave.rs:634`; slots 21
and 22 are bound at `crates/riptide-loader/src/hle/xuser.rs:693-694`; slots 16
and 17 are bound at `crates/riptide-loader/src/hle/xnetwork.rs:304-305`. The
test evidence for the three merged changes is
`docs/evidence/2026-12-07/2026-12-07-xgamesave-read-blob-data.md`,
`docs/evidence/2026-12-07/2026-12-07-xuser-privilege-async.md` and
`docs/evidence/2026-12-07/2026-12-07-xnetwork-hint-registration.md`.

## Slot verification

A temporary parser read the four vtables and the six table cells, then compared
the slot sets. It classifies `missing::<N>` as a missing stub, `fail` (E_FAIL)
and `net_fail` (ERROR_NETWORK_UNREACHABLE) as fixed stubs, `net_security_async`
as the async fixed failure, and every other binding as implemented.

```text
$ python C:\Users\Usuario\AppData\Local\Temp\opencode\hle_rows_check.py
XUser main source: 23/50 implemented; 27/50 stubs
  implemented: 0-14, 19-22, 33-34, 42, 47
  stubs: 15-18, 23-32, 35-41, 43-46, 48-49
  missing: 15, 35-38, 48-49
  fixed failure: 16-18, 23-32, 39-41, 43-46
XUser gamertag source: 4/4 implemented; 0/4 stubs
  implemented: 0-3
  stubs: (none)
  missing: (none)
  fixed failure: (none)
XGameSave source: 20/33 implemented; 13/33 stubs
  implemented: 0-7, 10, 13-14, 16-18, 20, 23-27
  stubs: 8-9, 11-12, 15, 19, 21-22, 28-32
  missing: 8-9, 11-12, 15, 19, 21-22, 28-32
  fixed failure: (none)
XNetworking source: 9/21 implemented; 12/21 stubs
  implemented: 0-5, 15-17
  stubs: 6-14, 18-20
  missing: 6-7, 18-20
  fixed failure: 9-14
  async fixed failure: 8
XUser main README: 23/50, 0-14, 19-22, 33-34, 42, 47
XUser main README: 27/50, 15-18, 23-32, 35-41, 43-46, 48-49
XUser gamertag README: 4/4 implemented; 0/4 stubs
XGameSave README: 20/33, 0-7, 10, 13-14, 16-18, 20, 23-27
XGameSave README: 13/33, 8-9, 11-12, 15, 19, 21-22, 28-32
XNetworking README: 9/21, 0-5, 15-17
XNetworking README: 12/21, 6-14, 18-20
README rows match the source vtables
```

## Gates

```text
$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/citation-check.py --path docs/hle/README.md
citation-check: checked 42 citation(s) in 1 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 442 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 374 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ git diff --check
(exit 0)
```

## Scope

Changed:

- `docs/hle/README.md` (the XUser, XGameSave and XNetworking rows, the XUser
  slot note and its slot 0 citation, and the XNetworking slot note)
- `docs/evidence/2026-12-07/2026-12-07-hle-registry-xgamesave-xuser-rows.md`
  (this file)
- `docs/evidence/INDEX.md` (regenerated)

No `.rs` file changed, no other provider row changed, no gate default changed,
and no game data or GPU workload was used. The XNetworking row and evidence
were added in the second commit after merging `upstream/master`; that merge also
brought in the #1385 and #1387 source changes and their evidence files.
