command: python tools/pe_census.test.py; python tools/pe_exports.test.py; python tools/wall-probe.test.py; python tools/hle-module-diff.test.py; python tools/slot-scan.test.py; python tools/tool-coverage.test.py
date: 2026-12-04
host: DESKTOP-6E325B7, Windows 11 Pro x64, Python 3.14.5, pefile 2024.8.26, capstone 5.0.7
result: PASS: the ordinal-only fixture prints ordinal:123 in pe_census and wall-probe, the named fixture is byte-identical, and the tool coverage gate reports 0 failures.
title: Cover ordinal-only PE imports in the fixture (#834, claim #845)

# Cover ordinal-only PE imports in the fixture (#834, claim #845)

`tools/pe_test_fixture.py` already wrote one named import. It now accepts
`ordinal=N`: the single OriginalFirstThunk and FirstThunk entry becomes
`0x8000000000000000 | N` and no hint/name record is written. The descriptor,
section layout, address tables, code, and unwind data are unchanged. With the
default `ordinal=None` every byte is the same as before. A wrapper,
`write_ordinal_pe_fixture(directory)`, uses ordinal 123 for the tests.

`pe_census.test.py` now builds that fixture and asserts the full census prints
`ordinal:123` under `[KERNEL32.dll]` and counts one imported symbol.
`wall-probe.test.py` builds it with a KERNEL32 HLE module and asserts the
ordinal appears in both the uncovered list and the call-site census. No parser
code changed and no binary fixture is committed.

## Acceptance 1: pe_census reports and counts the ordinal

The fixture is built at test time. The default report counts the symbol; the
`--full` report prints it because the default report is the memory/graphics
subset.

```powershell
$root = Join-Path $env:TEMP 'pe834-evidence'
New-Item -ItemType Directory -Force -Path "$root/ordinal" | Out-Null
python -c "import sys; from pathlib import Path; sys.path.insert(0, 'tools'); from pe_test_fixture import write_ordinal_pe_fixture; write_ordinal_pe_fixture(Path(sys.argv[1]))" "$root/ordinal"
python tools/pe_census.py "$root/ordinal/fixture.dll"
python tools/pe_census.py "$root/ordinal/fixture.dll" --full
```

Result: both commands exit 0. The default report counts one imported symbol and
the full census names it.

```text
imported_dlls: 1; delay_imported_dlls: 0
imported_symbols: 1
...
== full import census ==

[KERNEL32.dll]
  ordinal:123
```

## Acceptance 2: wall-probe reports the same ordinal

```powershell
New-Item -ItemType Directory -Force -Path "$root/hle" | Out-Null
$hle = @'
dlls: &["KERNEL32.dll"]
HleExport { name: "GetCurrentProcessId" }
'@
Set-Content -Encoding utf8 "$root/hle/title.rs" $hle
python tools/wall-probe.py --exe "$root/ordinal/fixture.dll" --hle "$root/hle" --top 5
```

Result: exit 0. The ordinal is in the uncovered list and in the imported-name
census, with the one static call site that the existing `.text` thunk reaches.

```text
imports: 1 symbols, 1 DLLs; console DLLs: 1
HLE: 1 module files, 1 exports; reference exports: 0

== uncovered console imports: 1 ==
  KERNEL32.dll!ordinal:123 iat_rva=0x10c0

== console imports by static call sites (top 5) ==
       1  MISSING KERNEL32.dll!ordinal:123
```

## Acceptance 3: the named-import fixture is byte-identical

The current builder and the builder at `upstream/master` (96f732e) each wrote a
default fixture into separate directories.

```powershell
New-Item -ItemType Directory -Force -Path "$root/named","$root/upstream/out" | Out-Null
git show upstream/master:tools/pe_test_fixture.py | Set-Content -Encoding utf8 "$root/upstream/pe_test_fixture.py"
python -c "import sys; from pathlib import Path; sys.path.insert(0, 'tools'); from pe_test_fixture import write_pe_fixture; write_pe_fixture(Path(sys.argv[1]))" "$root/named"
python -c "import sys; from pathlib import Path; sys.path.insert(0, sys.argv[1]); from pe_test_fixture import write_pe_fixture; write_pe_fixture(Path(sys.argv[2]))" "$root/upstream" "$root/upstream/out"
Get-FileHash "$root/named/fixture.dll","$root/upstream/out/fixture.dll" -Algorithm SHA256 | ForEach-Object { "$($_.Hash)  $($_.Path)" }
```

Result: both files have the same SHA-256. It also matches the hash recorded for
the pre-change fixture in `2026-12-04-pe-exports-errors.md`.

```text
DF80294CDF7E1A47EA7EAE41549DA6C68BEB88B8B60E0BBC7B55FC96FD1DCD1C  named/fixture.dll
DF80294CDF7E1A47EA7EAE41549DA6C68BEB88B8B60E0BBC7B55FC96FD1DCD1C  upstream/out/fixture.dll
```

## Acceptance 4: fixture-based tests and the coverage gate

```powershell
python tools/pe_census.test.py
python tools/pe_exports.test.py
python tools/wall-probe.test.py
python tools/hle-module-diff.test.py
python tools/slot-scan.test.py
python tools/tool-coverage.test.py
```

Result: every command exits 0. The coverage gate runs the updated tests and
reports no failures. The three known Windows-only failures are still executed
and counted, as the gate documents.

```text
pe_census.test.py:     Ran 2 tests ... OK
pe_exports.test.py:    Ran 3 tests ... OK
wall-probe.test.py:    Ran 7 tests ... OK
hle-module-diff.test.py: Ran 6 tests ... OK
slot-scan.test.py:     Ran 9 tests ... OK
tool-coverage: 30 tool(s): 27 covered, 3 allowlisted; 22 Python test file(s) ran, 22 reported at least one test, 3 known Windows-only failure(s), 0 failure(s)
```

## Acceptance 5: evidence gates

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

Result: both commands exit 0. The index is current and the changed evidence
file satisfies the strict contract.

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```
