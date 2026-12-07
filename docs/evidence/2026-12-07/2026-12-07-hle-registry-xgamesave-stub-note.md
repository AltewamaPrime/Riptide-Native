command: git grep -n "missing::<" -- crates/riptide-loader/src/hle/xgamesave.rs; python tools/citation-check.py; python tools/citation-check.py --path docs/hle/README.md; python tools/anchor-check.py; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict; python tools/payload-guard.py --diff-from upstream/master; git diff --check; git diff upstream/master --check
date: 2026-12-07
host: Microsoft Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: the XGameSave slot note names all 11 missing slots and identifies 21-22 as the only async read pair; the row counts stay 22/33 implemented and 11/33 stubs, and citation, anchor, evidence-index, evidence-check, payload-guard and git diff checks pass; no .rs file changed
title: Fix the XGameSave stub note so it names all 11 missing slots (#1414, claim #1423)

# Fix the XGameSave stub note so it names all 11 missing slots (#1414, claim #1423)

The XGameSave row in `docs/hle/README.md` was correct at `22/33`
implemented and `11/33` stubs, but its slot note claimed "only the async read
slots remain missing". The vtable at
`crates/riptide-loader/src/hle/xgamesave.rs:665-699` binds 11 missing slots,
and only slots 21-22 are the async read pair. PR #1410 (`b028c5ff`)
introduced the wrong wording while updating the row for #1398.

## Old and new note

Old (`docs/hle/README.md:48-50`, before this change):

```text
- XGameSave stubs are all `missing`: only the async read slots remain
  missing, which the module leaves for a capture to name
  (`crates/riptide-loader/src/hle/xgamesave.rs:665-699`).
```

New (`docs/hle/README.md:48-52`):

```text
- XGameSave stubs are all `missing`: slots 21-22 are the only async read
  pair (`XGameSaveReadBlobDataAsync`/`Result`); 8-9 are quota async/result,
  11-12 delete-container async/result, 15 `EnumerateContainerInfoByName`,
  19 `EnumerateBlobInfoByName`, and 30-32 are the Files folder/result/quota
  (`crates/riptide-loader/src/hle/xgamesave.rs:665-699`).
```

## Missing slot enumeration

`git grep -n "missing::<" -- crates/riptide-loader/src/hle/xgamesave.rs`
returns the 11 stubs below. The vtable comment elides the common prefix on
the async and by-name slots, so the family comes from the preceding
synchronous entry:

| Slots | Vtable comment | API family |
|---|---|---|
| 8-9 | `...Async`, `...Result` after slot 7 `XGameSaveGetRemainingQuota` | quota async/result |
| 11-12 | `...Async`, `...Result` after slot 10 `XGameSaveDeleteContainer` | delete-container async/result |
| 15 | `...ByName` after slot 14 `XGameSaveEnumerateContainerInfo` | `XGameSaveEnumerateContainerInfoByName` |
| 19 | `...ByName` after slot 18 `XGameSaveEnumerateBlobInfo` | `XGameSaveEnumerateBlobInfoByName` |
| 21-22 | `...Async`, `...Result` after slot 20 `XGameSaveReadBlobData` | `XGameSaveReadBlobDataAsync`/`Result` |
| 30-32 | `XGameSaveFilesGetFolderWithUiAsync`, `...Result`, `XGameSaveFilesGetRemainingQuota` | Files folder/result/quota |

Nine of the 11 stubs are therefore not async reads. The other two, slots
21-22, are the only async read pair.

## Gates

```text
$ git grep -n "missing::<" -- crates/riptide-loader/src/hle/xgamesave.rs
crates/riptide-loader/src/hle/xgamesave.rs:674:    missing::<8> as *const (),          // 8  ...Async
crates/riptide-loader/src/hle/xgamesave.rs:675:    missing::<9> as *const (),          // 9  ...Result
crates/riptide-loader/src/hle/xgamesave.rs:677:    missing::<11> as *const (),         // 11 ...Async
crates/riptide-loader/src/hle/xgamesave.rs:678:    missing::<12> as *const (),         // 12 ...Result
crates/riptide-loader/src/hle/xgamesave.rs:681:    missing::<15> as *const (),         // 15 ...ByName
crates/riptide-loader/src/hle/xgamesave.rs:685:    missing::<19> as *const (),         // 19 ...ByName
crates/riptide-loader/src/hle/xgamesave.rs:687:    missing::<21> as *const (),         // 21 ...Async
crates/riptide-loader/src/hle/xgamesave.rs:688:    missing::<22> as *const (),         // 22 ...Result
crates/riptide-loader/src/hle/xgamesave.rs:696:    missing::<30> as *const (),         // 30 XGameSaveFilesGetFolderWithUiAsync (2)
crates/riptide-loader/src/hle/xgamesave.rs:697:    missing::<31> as *const (),         // 31 ...Result (2)
crates/riptide-loader/src/hle/xgamesave.rs:698:    missing::<32> as *const (),         // 32 XGameSaveFilesGetRemainingQuota (2)

$ python tools/citation-check.py
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/citation-check.py --path docs/hle/README.md
citation-check: checked 42 citation(s) in 1 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 456 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 388 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ git diff --check
(exit 0)

$ git diff upstream/master --check
(exit 0)
```

## CI

The first run for head `27420f39` (run 47905632390) passed `msrv` and
`windows` but failed `linux` in `Install the pinned Rust toolchain` before
any Rust step ran. GitHub reported a critical Actions disruption at the
same time (https://stspg.io/cnznxb68y8n8, updated 2026-12-07 19:58 UTC).
The failure is an infrastructure failure, not the xmem parallel-test flake
and not a docs or evidence failure. This evidence-only refresh re-runs CI
after the incident was mitigated.

## Scope

- `docs/hle/README.md` (the XGameSave slot note only; the row counts and
  citations are unchanged)
- `docs/evidence/2026-12-07/2026-12-07-hle-registry-xgamesave-stub-note.md`
  (this file)
- `docs/evidence/INDEX.md` (regenerated)

No `.rs` file changed, no other provider row changed, and no game data, title
launch or GPU workload was used.
