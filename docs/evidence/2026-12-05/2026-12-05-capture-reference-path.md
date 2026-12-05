command: python tools/capture-reference.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; PowerShell 7.6.2; WSL2 Kali Linux Python 3.14.7; no GPU; no title
result: The capture-reference path assertion is portable on Windows and Linux, the case that failed before the fix now passes on both, and the gate is back to one known Windows-only failure.
title: Make the capture-reference path assertion portable and retire its known Windows failure (#896, claim #897)

# Make the capture-reference path assertion portable and retire its known Windows failure (#896, claim #897)

`tools/capture-reference.test.py::test_differing_pixels_respect_image_area`
built the expected diagnostic path with
`os.path.join(root, "run/menu-idle-1440p.compare.json")`. Windows keeps the
embedded `/`, while `tools/capture-reference.py:77` resolves every capture path
and prints the native separator. The expected string now comes from
`Path(root, "run", ...).resolve()`, the same normalization the tool applies.
The assertion still names the same file; only the separator handling changed.
No capture-reference behavior or diagnostic text changed.

## Root cause

`_relative()` in `tools/capture-reference.py` returns
`(root / path).resolve()`, which renders with `\` on Windows. The test helper
returned `os.path.join(root, "run/menu-idle-1440p.compare.json")`, which keeps
the `/` inside the second argument on Windows, so the same file produced two
different strings.

## Fix

```diff
+from pathlib import Path
+

 def _compare(root, exact=True, psnr=None, width=1, height=1, report_id=None, *, differing_pixels=None):
@@
-    path = os.path.join(root, "run/menu-idle-1440p.compare.json")
-    os.makedirs(os.path.dirname(path), exist_ok=True)
-    with open(path, "w", encoding="utf-8") as handle:
+    path = Path(root, "run", "menu-idle-1440p.compare.json").resolve()
+    path.parent.mkdir(parents=True, exist_ok=True)
+    with path.open("w", encoding="utf-8") as handle:
         json.dump(payload, handle)
-    return path
+    return str(path)
```

The helper resolves the path before writing, matching the resolved path the
tool reports. The test compares against that string unchanged.

## Red before the fix, Windows

Run against the upstream test file and the current `capture-reference.py`:

```powershell
$red = Join-Path $env:TEMP 'rt-896-red'
New-Item -ItemType Directory -Force -Path (Join-Path $red 'tools') | Out-Null
git show 5ed79d9:tools/capture-reference.test.py > (Join-Path $red 'tools\capture-reference.test.py')
Copy-Item tools\capture-reference.py (Join-Path $red 'tools\capture-reference.py') -Force
Push-Location $red
python tools\capture-reference.test.py
Pop-Location
```

```text
======================================================================
FAIL: test_differing_pixels_respect_image_area (__main__.ManifestTest.test_differing_pixels_respect_image_area) (count=7)
----------------------------------------------------------------------
Traceback (most recent call last):
  File "C:\Users\Usuario\AppData\Local\Temp\rt-896-red\tools\capture-reference.test.py", line 253, in test_differing_pixels_respect_image_area
    self.assertEqual(errors, [
    ~~~~~~~~~~~~~~~~^^^^^^^^^^
        f"capture[0] (menu/idle): {path}: differing_pixels (7) exceeds image area (6)"
        ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    ])
    ^^
AssertionError: Lists differ: ['cap[74 chars]\\run\\menu-idle-1440p.compare.json: differing[31 chars](6)'] != ['cap[74 chars]\\run/menu-idle-1440p.compare.json: differing_[30 chars](6)']

First differing element 0:
'capt[73 chars]\\run\\menu-idle-1440p.compare.json: differing[30 chars] (6)'
'capt[73 chars]\\run/menu-idle-1440p.compare.json: differing_[29 chars] (6)'

  ['capture[0] (menu/idle): '
-  'C:\\Users\\Usuario\\AppData\\Local\\Temp\\tmpsxmp63w0\\run\\menu-idle-1440p.compare.json: '
?                                                             ^^

+  'C:\\Users\\Usuario\\AppData\\Local\\Temp\\tmpsxmp63w0\\run/menu-idle-1440p.compare.json: '
?                                                             ^

   'differing_pixels (7) exceeds image area (6)']

----------------------------------------------------------------------
Ran 21 tests in 1.406s

FAILED (failures=1)
```

Exit 1. The only failure is the `count=7` subtest and the only difference is
`run\...` against `run/...` in the expected string.

## Green after the fix, Windows

```powershell
python tools/capture-reference.test.py
```

```text
.....................
----------------------------------------------------------------------
Ran 21 tests in 1.463s

OK
```

Exit 0.

## Green after the fix, WSL2 Kali Linux

```bash
cd /mnt/c/Users/Usuario/.local/share/opencode/worktree/e1240148c0a407295c60373ecfdd7f06b713d925/fix-896-capture-reference-path
python3 tools/capture-reference.test.py
```

```text
.....................
----------------------------------------------------------------------
Ran 21 tests in 1.234s

OK
```

Exit 0. The same test file covers both platforms; on Linux the resolved path
keeps `/`.

## Known-failure entry removed

`tools/tool-coverage.test.py` no longer lists `capture-reference.test.py`:

```diff
-# These two assert path or tool behaviour that differs on Windows. They are
-# executed and named here; Linux CI runs the same loop and fails on a real
-# regression. Each reason matches the failure seen on the Windows host.
+# This test cannot run on this Windows host because objdump is missing. It is
+# executed and named here; Linux CI runs the same loop and fails on a real
+# regression.
 KNOWN_WINDOWS_FAILURES = {
-    "capture-reference.test.py": (
-        "Asserts POSIX '/' paths in diagnostic messages; Windows renders '\\'."
-    ),
     "tls-boundary-check.test.py": (
```

## Tool-coverage gate

```powershell
python tools/tool-coverage.test.py
```

Relevant excerpt (full output names all 31 tools and 24 test files):

```text
PASS     capture-reference.test.py: 21 test(s) in 1.52s
WINDOWS  tls-boundary-check.test.py: 4 test(s), exit 1; known Windows-only failure (Its fixtures call objdump, which is not on this Windows host; Linux CI installs it.)
tool-coverage: 31 tool(s): 28 covered, 3 allowlisted; 23 Python test file(s) ran, 23 reported at least one test, 1 known Windows-only failure(s), 0 failure(s)
```

Exit 0, with exactly the `tls-boundary-check.test.py` known Windows failure
reported.

## Evidence gates

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Exit 0 for both.

## Scoped change

The change contains only the two tool test files, this evidence file, and the
regenerated index. The staged stat recorded before the commit:

```text
 .../2026-12-05/2026-12-05-capture-reference-path.md | 194 +++++++++++++++++++++
 docs/evidence/INDEX.md                             |   1 +
 tools/capture-reference.test.py                    |   9 +-
 tools/tool-coverage.test.py                        |   7 +-
 4 files changed, 202 insertions(+), 9 deletions(-)
```

No change to `tools/capture-reference.py`, its messages, or any other tool.
