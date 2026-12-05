command: python tools/run-wall.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; PowerShell 7.6.2; WSL2 Kali Linux Python 3.14.7; no GPU; no title
result: The repeat test resolves the child cwd before comparing, the subst alias repro fails before the fix and passes after it, run-wall passes on Windows and WSL, and the gate is back to two known Windows-only failures.
title: Resolve the run-wall child cwd alias and retire its known Windows failure (#882, claim #886)

# Resolve the run-wall child cwd alias and retire its known Windows failure (#882, claim #886)

`tools/run-wall.test.py:335` compared the child process's `Path.cwd()` with
`cwd.resolve()`. When the temporary root is an 8.3 short path or a `subst`
alias, the child keeps the alias while `resolve()` returns the long path, so
the paths name the same directory but compare unequal. The repeat test now
resolves both sides. The child's reported settings and the wall-probe
behaviour are unchanged.

## Root cause

PR #880, `windows-latest` run 47451977990, failed the repeat test:

```text
FAIL     run-wall.test.py: 20 test(s), exit 1; FAIL: test_repeat_reports_settings_label_and_presents_distribution (__main__.RunWallTest.test_repeat_reports_settings_label_and_presents_distribution)
```

The old assertion:

```python
self.assertEqual(Path(stdout.rstrip("\n")), cwd.resolve())
```

On the runner the temp root is `C:\Users\RUNNER~1\...`. The child inherits the
alias (or a `subst` drive) as its cwd; `Path.cwd()` prints it, while
`cwd.resolve()` expands the alias to the long path. Both sides must be
normalized.

## Fix

```diff
-            self.assertEqual(Path(stdout.rstrip("\n")), cwd.resolve())
+            # The child can keep an 8.3 or subst alias for its cwd; resolve both.
+            self.assertEqual(Path(stdout.rstrip("\n")).resolve(), cwd.resolve())
```

## Repro: subst short-path temp root

The repro maps a real directory under `%TEMP%` to a free drive letter with
`subst`, points `TEMP`/`TMP` at that drive, and runs only the repeat test. The
`finally` block removes the drive and the directory.

```powershell
$base = Join-Path $env:TEMP 'rt-882-subst'
New-Item -ItemType Directory -Force -Path $base | Out-Null
$used = (subst) -replace '^([A-Z]):.*$', '$1'
$letter = 88..83 | ForEach-Object { [string][char]$_ } | Where-Object { $_ -notin ($used -split '\s+') } | Select-Object -First 1
subst "${letter}:" $base
$env:TEMP = "${letter}:\"
$env:TMP = "${letter}:\"
try {
    python tools/run-wall.test.py RunWallTest.test_repeat_reports_settings_label_and_presents_distribution
    $code = $LASTEXITCODE
} finally {
    subst "${letter}:" /d
    Remove-Item -LiteralPath $base -Recurse -Force
    Remove-Item Env:TEMP -ErrorAction SilentlyContinue
    Remove-Item Env:TMP -ErrorAction SilentlyContinue
}
Write-Output "exit=$code"
exit $code
```

Before the fix, exit 1:

```text
subst X: -> C:\Users\Usuario\AppData\Local\Temp\rt-882-subst
F
======================================================================
FAIL: test_repeat_reports_settings_label_and_presents_distribution (__main__.RunWallTest.test_repeat_reports_settings_label_and_presents_distribution)
----------------------------------------------------------------------
Traceback (most recent call last):
  File "C:\Users\Usuario\.local\share\opencode\worktree\e1240148c0a407295c60373ecfdd7f06b713d925\fix-882-run-wall-cwd\tools\run-wall.test.py", line 335, in test_repeat_reports_settings_label_and_presents_distribution
    self.assertEqual(Path(stdout.rstrip("\n")), cwd.resolve())
    ~~~~~~~~~~~~~~~~^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
AssertionError: WindowsPath('X:/tmpnvosrbhx/work') != WindowsPath('C:/Users/Usuario/AppData/Local/Temp/rt-882-subst/tmpnvosrbhx/work')

----------------------------------------------------------------------
Ran 1 test in 1.138s

FAILED (failures=1)
exit=1
```

After the fix, exit 0, and no `subst` drive remains:

```text
subst X: -> C:\Users\Usuario\AppData\Local\Temp\rt-882-subst
.
----------------------------------------------------------------------
Ran 1 test in 1.141s

OK
exit=0
subst-after:
```

## Full run-wall test, Windows

```powershell
python tools/run-wall.test.py
```

```text
....................
----------------------------------------------------------------------
Ran 20 tests in 8.703s

OK
```

Exit 0.

## Full run-wall test, WSL2 Kali Linux

```bash
cd /mnt/c/Users/Usuario/.local/share/opencode/worktree/e1240148c0a407295c60373ecfdd7f06b713d925/fix-882-run-wall-cwd && python3 tools/run-wall.test.py
```

```text
....................
----------------------------------------------------------------------
Ran 20 tests in 7.732s

OK
```

Exit 0.

## Known-failure entry removed

`tools/tool-coverage.test.py` no longer lists `run-wall.test.py`:

```diff
-# These three assert path or tool behaviour that differs on Windows. They are
+# These two assert path or tool behaviour that differs on Windows. They are
 KNOWN_WINDOWS_FAILURES = {
     "capture-reference.test.py": (
         "Asserts POSIX '/' paths in diagnostic messages; Windows renders '\\'."
     ),
-    "run-wall.test.py": (
-        "Its repeat test compares the child's cwd, which keeps the runner's 8.3 "
-        "temp alias, with Path.resolve(); resolve the child path in the test."
-    ),
     "tls-boundary-check.test.py": (
```

## Tool-coverage gate

```powershell
python tools/tool-coverage.test.py
```

Relevant excerpt (full output names all 31 tools and 24 test files):

```text
PASS     run-wall.test.py: 20 test(s) in 8.85s
WINDOWS  capture-reference.test.py: 21 test(s), exit 1; known Windows-only failure (Asserts POSIX '/' paths in diagnostic messages; Windows renders '\'.)
WINDOWS  tls-boundary-check.test.py: 4 test(s), exit 1; known Windows-only failure (Its fixtures call objdump, which is not on this Windows host; Linux CI installs it.)
tool-coverage: 31 tool(s): 28 covered, 3 allowlisted; 23 Python test file(s) ran, 23 reported at least one test, 2 known Windows-only failure(s), 0 failure(s)
```

Exit 0, with exactly the two remaining entries reported.

## Scoped change

The working-tree change contains only the two tool test files, this evidence
file, and the regenerated index. The staged stat recorded before the commit:

```text
 .../2026-12-05/2026-12-05-run-wall-cwd-alias.md    | 185 +++++++++++++++++++++
 docs/evidence/INDEX.md                             |   1 +
 tools/run-wall.test.py                             |   3 +-
 tools/tool-coverage.test.py                        |   6 +-
 4 files changed, 189 insertions(+), 6 deletions(-)
```

No change to `tools/run-wall.py`, the child's reported settings, or the
wall-probe behaviour.
