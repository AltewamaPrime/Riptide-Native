command: python tools/progress.test.py
date: 2026-12-04
host: Windows 11 Pro x64; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: Unknown, numeric, negative, and padded tests values now fail with the named contract error, while "not measured", 0, and 123 pass; rendered SVG and README bytes are unchanged for accepted values and all 22 progress tests pass.
title: Restrict progress tests values (#833, claim #843)

# Restrict progress tests values (#833, claim #843)

`tools/progress.py:67-75` accepted any non-empty string for `tests`, so a typo such as
`tests = "garbage"` or `tests = "12"` rendered green. The plan allows an integer or the
explicit `"not measured"` sentinel (`docs/plans/README-progress.md:98`).

## Change

- `tools/progress.py:67-72` accepts `tests` only as a non-negative integer (excluding
  `bool`) or as the exact string `"not measured"`.
- `tools/progress.py:72` now names both accepted forms:
  `tests must be a non-negative integer or "not measured"`.
- `tools/progress.test.py:63` keeps the sentinel accepted.
- `tools/progress.test.py:66` keeps a non-negative integer accepted.
- `tools/progress.test.py:70-89` rejects an unknown string, a numeric string, a negative
  integer, and a padded sentinel, and checks both accepted forms in the message.

The SVG and README renderers are unchanged.

## Before

The new rejection tests failed against the unmodified validator:

```powershell
python tools/progress.test.py
```

```text
FAIL: test_tests_rejects_a_negative_integer
AssertionError: '"not measured"' not found in 'tests must be a non-negative integer or a non-empty string'

FAIL: test_tests_rejects_a_numeric_string
AssertionError: ValueError not raised

FAIL: test_tests_rejects_a_padded_sentinel
AssertionError: ValueError not raised

FAIL: test_tests_rejects_an_unknown_string
AssertionError: ValueError not raised

Ran 22 tests in 0.003s

FAILED (failures=4)
```

`"12"`, `"garbage"`, and `" not measured "` were accepted; `-1` was rejected with the old
message that still advertised a non-empty string.

## After

```powershell
python tools/progress.test.py
python tools/progress.py --check
```

```text
......................
----------------------------------------------------------------------
Ran 22 tests in 0.002s

OK
progress: up to date
```

The existing render tests are unchanged and pass; `--check` confirms `docs/status.svg`
and the README progress block are byte-identical to the committed files. The live
`docs/STATUS.md` uses `tests = "not measured"` (`docs/STATUS.md:14`).

## Accepted values render byte-identically

A temporary comparison script loads `git show upstream/master:tools/progress.py` and the
worktree `tools/progress.py`, normalizes accepted values, and hashes both renderings with
the fixed snapshot date `2026-12-04`:

```powershell
python C:\Users\Usuario\AppData\Local\Temp\opencode\progress-833-compare.py
```

```text
tests='not measured' render_svg old=3acdfaec0c62ad825273f7221fa3c393f52c280cdc01adf7c10f162fc6ccfd3c new=3acdfaec0c62ad825273f7221fa3c393f52c280cdc01adf7c10f162fc6ccfd3c identical=True
tests='not measured' render_readme old=c1244a63a9acb5984f29b021f3763b1056bc2dfefcca1599710e6e6b9ed62877 new=c1244a63a9acb5984f29b021f3763b1056bc2dfefcca1599710e6e6b9ed62877 identical=True
tests=0 render_svg old=30a82438c8ba9dcd9bd0aea388d169c96c9c694179fc5b4b0bd226b77fed7af7 new=30a82438c8ba9dcd9bd0aea388d169c96c9c694179fc5b4b0bd226b77fed7af7 identical=True
tests=0 render_readme old=194c2cf96a1cc483cf4e469df158e74f015c3b6f24d82a6049696278c8be2eea new=194c2cf96a1cc483cf4e469df158e74f015c3b6f24d82a6049696278c8be2eea identical=True
tests=123 render_svg old=b9a6b610076c3b274d20f0e27db5ea0fad622c2a262a7dbb91cd618dfc086a92 new=b9a6b610076c3b274d20f0e27db5ea0fad622c2a262a7dbb91cd618dfc086a92 identical=True
tests=123 render_readme old=16aff8bbe21549ed65937b3eaac727e89acd7ee1d94d6116105210ad453aefee new=16aff8bbe21549ed65937b3eaac727e89acd7ee1d94d6116105210ad453aefee identical=True
```

## Tool suite

The CI loop over every `tools/*.test.py` also ran. `progress.test.py` passes. Three
pre-existing Windows-only failures remain in `capture-reference.test.py`,
`tls-boundary-check.test.py`, and `visual-regressions.test.py`; `tool-coverage.test.py`
classifies them as known Windows-only failures and reports 0 failures for the suite.

## Evidence gates

Run after the commit:

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-index.ps1 -Check -Strict
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Both exit 0.
