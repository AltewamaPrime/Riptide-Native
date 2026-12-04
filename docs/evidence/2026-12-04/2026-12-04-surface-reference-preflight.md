command: python tools/hle-module-diff.test.py; python tools/wall-probe.test.py
date: 2026-12-04
host: Windows 11; Python 3.14.5; PowerShell 7.6.2 for the gates; synthetic PE fixture; no GPU; no title
result: hle-module-diff and wall-probe now exit 2 with a named error for a missing, empty or explicitly empty reference directory; hle-module-diff does the same for a missing or empty HLE directory; a valid supplied reference is still reported, wall-probe without --ref still works, and both self-test suites pass.
title: Surface reference preflight rejects missing or empty dirs (#813, claim #822)

# Surface reference preflight rejects missing or empty dirs (#813, claim #822)

`tools/hle-module-diff.py` and `tools/wall-probe.py` now check a supplied
reference directory before parsing it. The directory must exist and contain at
least one `.rs` file. `hle-module-diff` applies the same check to `--hle`.
`wall-probe --ref` stays optional when it is omitted. The parsing regexes and
report columns are unchanged.

Preflight code: `tools/hle-module-diff.py:23` (`require_module_dir`, called at
lines 54 and 56) and `tools/wall-probe.py:47` (`require_reference_dir`, called
at line 242).

## Focused self-tests

```powershell
python tools/hle-module-diff.test.py; python tools/wall-probe.test.py
```

```text
......
----------------------------------------------------------------------
Ran 6 tests in 0.504s

OK
......
----------------------------------------------------------------------
Ran 6 tests in 0.673s

OK
```

Exit 0. The new cases are
`test_missing_reference_directory_exits_2_with_named_error`,
`test_empty_reference_directory_exits_2_with_named_error`,
`test_missing_reference_is_named_before_a_missing_hle`,
`test_missing_hle_directory_exits_2_with_named_error`, and
`test_empty_hle_directory_exits_2_with_named_error` for `hle-module-diff`,
plus the missing, empty and explicitly empty reference cases and the valid
supplied-reference case for `wall-probe`. The valid case asserts
`reference exports: 1` and one reference string. The explicitly empty case
passes `--ref ""` directly through `subprocess`, because PowerShell drops an
empty native argument; it asserts exit 2, `reference directory not found`, and
empty stdout. The existing synthetic-fixture report tests and the two existing
`wall-probe` tests still pass, including the first one, which omits `--ref`.

## Full Python tool self-test gate

```powershell
python tools/tool-coverage.test.py
```

```text
PASS     hle-module-diff.test.py: 6 test(s) in 0.59s
PASS     wall-probe.test.py: 6 test(s) in 0.77s
tool-coverage: 30 tool(s): 26 covered, 4 allowlisted; 22 Python test file(s) ran, 22 reported at least one test, 3 known Windows-only failure(s), 0 failure(s)
```

Exit 0. The excerpt keeps the two touched suites and the summary. The three
`WINDOWS` lines are the allowlisted Windows-only failures documented in
`tools/tool-coverage.test.py`; they are reported and not counted as failures.

## Fixture

The PE is synthetic and comes from `tools/pe_test_fixture.py`. It contains one
import and two exports and no title bytes.

```powershell
$base = Join-Path $env:TEMP 'riptide-813-surface-ref'
New-Item -ItemType Directory -Path (Join-Path $base 'empty-ref') | Out-Null
New-Item -ItemType Directory -Path (Join-Path $base 'valid-ref') | Out-Null
Set-Content -Path (Join-Path $base 'valid-ref\process.rs') -Value "dlls: &[`"kernel32.dll`"]`nhle_export!(FixtureAlpha)`n"
python -c "import sys; sys.path.insert(0, 'tools'); from pathlib import Path; from pe_test_fixture import write_pe_fixture; print(write_pe_fixture(Path(r'$base')))"
```

```text
C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\fixture.dll
```

`$base\missing-ref` is not created. All commands below ran from the repository
root, so the default `--hle` resolves to `crates/riptide-loader/src/hle`.

## Missing reference directory

```powershell
python tools/hle-module-diff.py --ref (Join-Path $base 'missing-ref') --exe (Join-Path $base 'fixture.dll')
```

```text
reference directory not found: C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\missing-ref
```

Exit 2. No report is printed.

```powershell
python tools/wall-probe.py --exe (Join-Path $base 'fixture.dll') --ref (Join-Path $base 'missing-ref')
```

```text
reference directory not found: C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\missing-ref
```

Exit 2. No probe report is printed.

## Empty reference directory

```powershell
python tools/hle-module-diff.py --ref (Join-Path $base 'empty-ref') --exe (Join-Path $base 'fixture.dll')
```

```text
no reference modules found under C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\empty-ref
```

Exit 2. No report is printed.

```powershell
python tools/wall-probe.py --exe (Join-Path $base 'fixture.dll') --ref (Join-Path $base 'empty-ref')
```

```text
no reference modules found under C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\empty-ref
```

Exit 2. No probe report is printed.

An explicit `--ref ""` takes the same path. The reference check runs before the
HLE check in `hle-module-diff`, so the reference error is still the named one
when the default `--hle` is absent; `test_missing_reference_is_named_before_a_missing_hle`
covers that ordering.

## HLE preflight in hle-module-diff

```powershell
python tools/hle-module-diff.py --hle (Join-Path $base 'missing-hle') --ref (Join-Path $base 'valid-ref') --exe (Join-Path $base 'fixture.dll')
```

```text
HLE directory not found: C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\missing-hle
```

Exit 2.

```powershell
python tools/hle-module-diff.py --hle (Join-Path $base 'empty-ref') --ref (Join-Path $base 'valid-ref') --exe (Join-Path $base 'fixture.dll')
```

```text
no HLE modules found under C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\empty-ref
```

Exit 2.

## Valid reference still works

```powershell
python tools/hle-module-diff.py --ref (Join-Path $base 'valid-ref') --exe (Join-Path $base 'fixture.dll')
```

```text
ours: 11 files, 14 DLLs, 60 exports
reference: 1 files

== reference modules with no DLL served by our HLE ==

static imports behind unserved reference families: 0

== reference exports damped by wildcard DLLs (informational) ==
```

Exit 0.

```powershell
python tools/wall-probe.py --exe (Join-Path $base 'fixture.dll') --ref (Join-Path $base 'valid-ref') --top 5
```

```text
image: C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\fixture.dll
imports: 1 symbols, 1 DLLs; console DLLs: 9
HLE: 11 module files, 60 exports; reference exports: 1
time to parse: 0.0s

== uncovered console imports: 0 ==

== console imports by static call sites (top 5) ==

== reference export names present as title strings, not in HLE: 0 ==

total: 0.1s
```

Exit 0.

## Optional reference omitted

```powershell
python tools/wall-probe.py --exe (Join-Path $base 'fixture.dll') --top 5
```

```text
image: C:\Users\Usuario\AppData\Local\Temp\riptide-813-surface-ref\fixture.dll
imports: 1 symbols, 1 DLLs; console DLLs: 9
HLE: 11 module files, 60 exports; reference exports: 0
time to parse: 0.2s

== uncovered console imports: 0 ==

== console imports by static call sites (top 5) ==

total: 0.2s
```

Exit 0. The optional reference path is unchanged.

## Evidence gates

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Both commands exit 0.
