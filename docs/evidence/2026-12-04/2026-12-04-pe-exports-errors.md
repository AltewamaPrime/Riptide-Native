command: python tools/pe_exports.test.py
date: 2026-12-04
host: DESKTOP-6E325B7, Windows 11 Pro x64, Python 3.14.5, pefile 2024.8.26
result: PASS: pe_exports exits 2 with named messages for a missing export directory and a non-numeric ordinal; the happy path is unchanged.

# Name pe_exports error paths (#816, claim #826)

`tools/pe_exports.py` parsed `int(value, 0)` and read
`pe.DIRECTORY_ENTRY_EXPORT` without guards. A non-numeric ordinal raised
`ValueError` and a PE without an export directory raised `AttributeError`; both
printed a traceback and exited 1. The tool now prints `invalid ordinal: <value>`
or `no export directory: <path>` to stderr and exits 2.

`tools/pe_test_fixture.py` gained `write_pe_fixture(directory, exports=False)`,
which zeros only the export directory entry. The default call is unchanged.

## Before the fix

Command:

```powershell
python tools/pe_exports.py <no-export-fixture> 7
python tools/pe_exports.py <normal-fixture> notanumber
```

Result: both commands exited 1 with a Python traceback
(`AttributeError: 'PE' object has no attribute 'DIRECTORY_ENTRY_EXPORT'` and
`ValueError: invalid literal for int() with base 0: 'notanumber'`).

## Acceptance 1: PE without an export directory

Command:

```powershell
$root = Join-Path $env:TEMP 'pe816-acceptance'
$noExports = Join-Path $root 'no-exports'
$normal = Join-Path $root 'normal'
New-Item -ItemType Directory -Force -Path $noExports,$normal | Out-Null
python -c "import sys; from pathlib import Path; sys.path.insert(0, 'tools'); from pe_test_fixture import write_pe_fixture; write_pe_fixture(Path(sys.argv[1]), exports=False)" $noExports
python -c "import sys; from pathlib import Path; sys.path.insert(0, 'tools'); from pe_test_fixture import write_pe_fixture; write_pe_fixture(Path(sys.argv[1]))" $normal
python tools/pe_exports.py (Join-Path $noExports 'fixture.dll') 7
```

Result: exit 2, no traceback.

```text
no export directory: C:\Users\Usuario\AppData\Local\Temp\pe816-acceptance\no-exports\fixture.dll
```

## Acceptance 2: non-numeric ordinal

Command:

```powershell
$root = Join-Path $env:TEMP 'pe816-acceptance'
$normal = Join-Path $root 'normal'
python tools/pe_exports.py (Join-Path $normal 'fixture.dll') notanumber
```

Result: exit 2, no traceback.

```text
invalid ordinal: notanumber
```

## Acceptance 3: happy path unchanged

Command:

```powershell
$root = Join-Path $env:TEMP 'pe816-acceptance'
$normal = Join-Path $root 'normal'
python tools/pe_exports.py (Join-Path $normal 'fixture.dll') 7 8
```

Result: exit 0, the two named exports are still reported.

```text
file: C:\Users\Usuario\AppData\Local\Temp\pe816-acceptance\normal\fixture.dll
name: fixture.dll
ordinal_base: 7 functions: 2 names: 2
timestamp: 0x0
sha256: df80294cdf7e1a47ea7eae41549da6c68beb88b8b60e0bbc7b55fc96fd1dcd1c
  #7 -> FixtureBeta
  #8 -> FixtureAlpha
exported: 2
```

## Happy-path fixture is byte-identical

Command:

```powershell
$tmp = Join-Path $env:TEMP 'pe816-fixture-diff'
New-Item -ItemType Directory -Force -Path "$tmp/old/out","$tmp/new/out" | Out-Null
git show acf94d8:tools/pe_test_fixture.py | Set-Content -Encoding utf8 "$tmp/old/pe_test_fixture.py"
Copy-Item tools/pe_test_fixture.py "$tmp/new/pe_test_fixture.py"
python -c "import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); from pe_test_fixture import write_pe_fixture; write_pe_fixture(Path(sys.argv[2]))" "$tmp/old" "$tmp/old/out"
python -c "import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); from pe_test_fixture import write_pe_fixture; write_pe_fixture(Path(sys.argv[2]))" "$tmp/new" "$tmp/new/out"
Get-FileHash "$tmp/old/out/fixture.dll","$tmp/new/out/fixture.dll" -Algorithm SHA256
```

Result: both builders produce the same bytes.

```text
DF80294CDF7E1A47EA7EAE41549DA6C68BEB88B8B60E0BBC7B55FC96FD1DCD1C  old/out/fixture.dll
DF80294CDF7E1A47EA7EAE41549DA6C68BEB88B8B60E0BBC7B55FC96FD1DCD1C  new/out/fixture.dll
```

## Acceptance 4: tests and coverage gate

Command:

```powershell
python tools/pe_exports.test.py
python tools/tool-coverage.test.py
```

Result: PASS, 3 tests, and the coverage gate runs the file and counts all 3.

```text
...
----------------------------------------------------------------------
Ran 3 tests in 0.151s

OK
```

```text
tool-coverage: checking 30 tool script(s) in tools/
COVERED  pe_exports.py -> pe_exports.test.py
tool-coverage: running 23 Python test file(s)
PASS     pe_exports.test.py: 3 test(s) in 0.25s
tool-coverage: 30 tool(s): 26 covered, 4 allowlisted; 22 Python test file(s) ran, 22 reported at least one test, 3 known Windows-only failure(s), 0 failure(s)
```

## Acceptance 5: evidence gates

Command:

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

Result: PASS, index up to date and every changed evidence file satisfies the
strict contract.

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```
