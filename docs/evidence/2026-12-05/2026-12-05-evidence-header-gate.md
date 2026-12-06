command: powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.tests.ps1; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -WriteAllowlist; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
date: 2026-12-05
host: Windows 11 10.0.26200.0; PowerShell 7.6.2 and Windows PowerShell 5.1.26100.8115; NVIDIA GeForce RTX 5080; no title
result: Strict mode gates the four evidence fields, 187 existing incomplete entries are grandfathered by a sorted allowlist, a new incomplete entry fails, a completed listed entry fails as stale, and regeneration removes it.
title: Gate new evidence headers with a shrinking allowlist (#978, claim #979)

# Gate new evidence headers with a shrinking allowlist (#978, claim #979)

`tools/evidence-check.ps1 -Strict` already required `command:`, `date:`, `host:`
and `result:`, but CI ran it only over changed entries. A new incomplete entry
failed the changed check, while a full strict run failed on 187 files that
predate the contract. This change adds a shrinking allowlist, so the full strict
check can run on every pull request without backfilling or editing any existing
entry.

## Checker change

`-WriteAllowlist` scans every evidence entry with the strict field rules and
writes `docs/evidence/header-allowlist.txt`. Strict mode reads the list when it
exists:

- an unlisted entry missing a field fails;
- a listed entry missing a field passes;
- a listed entry that now has all four fields fails as a stale entry;
- regenerating the list drops entries that gained their fields.

The allowlist is UTF-8 without BOM, LF line endings, one repo-relative path per
line with forward slashes, sorted ordinal, and ends with a newline. `-Check` is
accepted as an explicit check mode, matching `tools/evidence-index.ps1 -Check`.

## Generated allowlist

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-check.ps1 -WriteAllowlist
```

```text
wrote docs/evidence/header-allowlist.txt (187 entries)
```

The set comes from the current tree, not a hardcoded count. A second run
produced the same SHA256, `C34C4F15181EBE19BF001FB4B0B387C8F7365D81FE0C0DEEAB2E6BD0719FE8DF`.
The bytes start with `100,111,99` (`doc`, no BOM), contain 187 LF and 0 CRLF
line endings, are ordinal-sorted, and contain no duplicate paths. First and last
entries:

```text
docs/evidence/2026-12-02/2026-12-02-barrier-tracker.md
docs/evidence/2026-12-03/2026-12-03-xmem-scatter-storage-wall.md
```

## Self-test

The self-test creates a git fixture under `docs/evidence` with a complete entry,
an incomplete entry in the allowlist, a newly added incomplete entry, and an
allowlisted entry that is later completed. It asserts the exact sorted file
content, the exit codes, the named failures, and that regeneration removes the
completed entry.

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-check.tests.ps1
```

```text
PASS strict passes an allowlisted incomplete entry and fails an unlisted one
PASS strict fails a stale allowlist entry
PASS -WriteAllowlist writes a sorted repo-relative set and removes completed files
PASS evidence-check self-test
```

Exit 0. The same file exits 0 under Windows PowerShell 5.1.26100.8115 with
`powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tools\evidence-check.tests.ps1`.

## Strict gate

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-check.ps1 -Check -Strict
powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tools\evidence-check.ps1 -Check -Strict
```

```text
checked 317 evidence files in strict mode; 0 missing; allowlist 187 entries, 0 stale
```

Exit 0 under both hosts. The 187 listed entries are still incomplete. This file
carries all four fields and is not listed.

## CI

The windows job runs the full strict check on pull requests, next to the
unchanged changed-entry step:

```yaml
      - name: Check evidence headers
        if: github.event_name == 'pull_request'
        shell: pwsh
        run: ./tools/evidence-check.ps1 -Check -Strict
```

No matrix, cache, trigger, or existing step changes.

## Evidence gates

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-index.ps1 -Check -Strict
```

```text
docs/evidence/INDEX.md is up to date
```

Exit 0.

## Final commit state

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-check.ps1 -Changed upstream/master -Strict
```

```text
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 187 entries, 0 stale
```

Exit 0. The changed entry is this file.

```powershell
git diff --name-only upstream/master...HEAD
```

```text
.github/workflows/ci.yml
docs/evidence/2026-12-05/2026-12-05-evidence-header-gate.md
docs/evidence/INDEX.md
docs/evidence/README.md
docs/evidence/header-allowlist.txt
tools/evidence-check.ps1
tools/evidence-check.tests.ps1
```

The diff contains only the seven scoped files. No existing evidence entry is
modified. `INDEX.md` is regenerated by `tools/evidence-index.ps1`, and
`header-allowlist.txt` is generated by `-WriteAllowlist`.
