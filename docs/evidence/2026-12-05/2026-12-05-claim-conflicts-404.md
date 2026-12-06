command: python tools/claim-conflicts.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: A 404 on one closing issue prints claim=missing and keeps every other row; a non-404 failure still aborts; 18 offline tests pass.
title: Report a missing closing issue instead of aborting claim-conflicts --check (#964, claim #967)

# 2026-12-05: report a missing closing issue in claim-conflicts (#964, claim #967)

`tools/claim-conflicts.py --check` collected every closing reference with a dict
comprehension before `evaluate()`. `GitHub._api` raised `SystemExit` on any
`gh api` failure, so one PR that names a nonexistent issue (`Closes #999999`,
deleted or transferred) aborted the whole audit before any row printed. The
`claim=missing` branch in `evaluate()` existed but was unreachable on a 404.

## Change

- `GitHub._api` now raises a typed `NotFound` (a `SystemExit` subclass, so an
  uncaught 404 keeps the old loud exit) only when the `gh` detail carries
  `HTTP 404`. Every other non-zero exit still raises the original `SystemExit`.
- `fetch_issues` fetches each closing issue, keeps `None` for a 404, and leaves
  `evaluate()` to print its existing `_missing_issue_row`. One missing issue no
  longer hides the other rows.
- `--check` exits 1 because the missing row fails closed (unless `--allow`
  covers that PR). `--pr` still exits 0 and prints only its rows. Row grammar,
  claim signals and `--allow` are unchanged.

## Offline self-test

The first new cases were written before the fix; they failed with
`AttributeError: module 'claim_conflicts' has no attribute 'NotFound'` (5
errors) before the typed error existed.

Command:

```powershell
python tools/claim-conflicts.test.py
```

```text
.....................
----------------------------------------------------------------------
Ran 21 tests in 0.002s

OK
```

Result: exit 0. The new cases assert the exact `--check` row set with
`#955 closes #950 claim=missing author=@AltewamaPrime CONFLICT` plus the four
other rows and exit 1; the same row with `--allow 955` and exit 0; the `--pr`
missing row with exit 0; `_api` mapping `HTTP 404` to `NotFound`; `HTTP 500`
still raising the original `SystemExit` message; and a `NotFound` from the
pull or open-pulls endpoint still escaping `main` before any issue is fetched.

## Tool coverage

Command:

```powershell
python tools/tool-coverage.test.py 2>&1 | Select-String -Pattern 'claim-conflicts|^tool-coverage:'
```

Relevant excerpt (the full run names all 33 tools):

```text
tool-coverage: checking 33 tool script(s) in tools/
COVERED  claim-conflicts.py -> claim-conflicts.test.py
tool-coverage: running 26 Python test file(s)
PASS     claim-conflicts.test.py: 21 test(s) in 0.13s
tool-coverage: 33 tool(s): 30 covered, 3 allowlisted; 25 Python test file(s) ran, 25 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Result: exit 0.

## Evidence gates

Command:

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-index.ps1 -Check -Strict
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Result: exit 0 for both.

## Scoped change

Command:

```powershell
git diff --stat upstream/master -- tools/claim-conflicts.py tools/claim-conflicts.test.py
```

```text
 tools/claim-conflicts.py      |  33 ++++++++++--
 tools/claim-conflicts.test.py | 119 ++++++++++++++++++++++++++++++++++++++++--
 2 files changed, 146 insertions(+), 6 deletions(-)
```

The evidence file and the regenerated `docs/evidence/INDEX.md` join the commit,
for four scoped files in total. No claim signals, row grammar, `--pr` exit
contract, workflow, or issue mutation changed.
