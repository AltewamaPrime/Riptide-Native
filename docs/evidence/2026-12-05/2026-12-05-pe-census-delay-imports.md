command: python tools/pe_census.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; pefile 2024.8.26; PowerShell 7.6.2; no GPU; no title
result: A delay-imported xmem.dll!XMemAlloc appears in the memory-relevant, xmem.dll and --full sections marked (delay); static-only output is byte-identical to upstream/master.
title: Include delay imports in pe_census detail sections (#911, claim #922)

# Include delay imports in pe_census detail sections (#911, claim #922)

`tools/pe_census.py` parsed `IMAGE_DIRECTORY_ENTRY_DELAY_IMPORT` into a separate
`delay` map and reported `delay_imported_dlls`, but the memory-relevant,
`xmem.dll`, `d3d12 / xg / bvh` and `--full` sections iterated only the static
`imports` map. A delay-loaded `xmem.dll!XMemAlloc` was counted and invisible.

## Fix

`import_groups()` yields the static map first with an empty marker, then the
delay map with the ` (delay)` group marker. All four detail sections iterate it,
so a delay group is named as `[xmem.dll] (delay)` and cannot be mistaken for a
static one. `imported_dlls` and `imported_symbols` still count static imports
only; `delay_imported_dlls` keeps its existing meaning. The static group text is
unchanged.

## Fixture

`tools/pe_test_fixture.py` gains `delay=True` and `write_delay_pe_fixture`. The
delay fixture extends `.rdata` to RVA `0x11a8` and adds one descriptor plus the
zero terminator, the DLL name, the delay INT and IAT, and a hint/name entry:

| RVA | bytes |
| --- | --- |
| `0x1120` | `ImgDelayDescr` with `grAttrs=1`, `szName=0x1160`, `phmod=0x11a0`, `pIAT=0x1180`, `pINT=0x1170` |
| `0x1140` | zero descriptor ending the directory |
| `0x1160` | `xmem.dll` |
| `0x1170` | delay INT: `0x1190`, then zero |
| `0x1180` | delay IAT: `0x1190`, then zero |
| `0x1190` | hint 0 plus `XMemAlloc` |
| `0x11a0` | zero module-handle slot |

The directory entry is `(0x1120, 64)`. `write_delay_pe_fixture(directory, dll,
symbol)` reuses the same slots for another delay import; the graphics test uses
`d3d12.dll!CreateDevice`.

The static calls to `write_pe_fixture` are unchanged; the same builder before
and after this change produces the same fixture bytes:

```text
static: before=df80294cdf7e1a47ea7eae41549da6c68beb88b8b60e0bbc7b55fc96fd1dcd1c after=df80294cdf7e1a47ea7eae41549da6c68beb88b8b60e0bbc7b55fc96fd1dcd1c identical=True
ordinal: before=9f9cacfa3a644c123a05b92d442127df2d884adc299c94aa3f04d3ecc12e5036 after=9f9cacfa3a644c123a05b92d442127df2d884adc299c94aa3f04d3ecc12e5036 identical=True
```

## Verification

The new test failed before the fix, on the missing delay symbol, and passes
after it:

```text
$ python tools/pe_census.test.py -v
test_delay_graphics_import_is_reported_in_graphics_section (__main__.PeCensusTest.test_delay_graphics_import_is_reported_in_graphics_section) ... ok
test_delay_import_is_reported_in_detail_sections (__main__.PeCensusTest.test_delay_import_is_reported_in_detail_sections) ... ok
test_empty_file_is_named_not_a_pe (__main__.PeCensusTest.test_empty_file_is_named_not_a_pe) ... ok
test_full_census_reports_static_import_and_named_exports (__main__.PeCensusTest.test_full_census_reports_static_import_and_named_exports) ... ok
test_missing_path_is_named (__main__.PeCensusTest.test_missing_path_is_named) ... ok
test_ordinal_only_import_is_reported_and_counted (__main__.PeCensusTest.test_ordinal_only_import_is_reported_and_counted) ... ok

----------------------------------------------------------------------
Ran 6 tests in 0.412s

OK
```

Before the fix the same tests stopped at `AssertionError: '  XMemAlloc' not
found in []` in the memory-relevant section, and the graphics section was
empty for the `d3d12.dll!CreateDevice` delay fixture.

The delay fixture is visible in both detail modes:

```text
$ python tools/pe_census.py C:\Users\Usuario\AppData\Local\Temp\opencode\pe911\fixtures\delay\fixture.dll
file: C:\Users\Usuario\AppData\Local\Temp\opencode\pe911\fixtures\delay\fixture.dll
machine: 0x8664
image_base: 0x180000000
entry_rva: 0x2000
sections: 3
imported_dlls: 1; delay_imported_dlls: 1
imported_symbols: 1

== memory-relevant imports ==

[xmem.dll] (delay)
  XMemAlloc

== xmem.dll imports ==
[xmem.dll] (delay)
  XMemAlloc

== d3d12 / xg / bvh imports ==

== exports ==
  FixtureAlpha rva=0x1104
  FixtureBeta rva=0x1100
```

```text
$ python tools/pe_census.py C:\Users\Usuario\AppData\Local\Temp\opencode\pe911\fixtures\delay\fixture.dll --full
...
== full import census ==

[KERNEL32.dll]
  GetCurrentProcessId

[xmem.dll] (delay)
  XMemAlloc
```

`imported_symbols` stays `1`: the delay symbol is not added to the static
count.

The same fixture builder with `d3d12.dll!CreateDevice` covers the graphics
section. The base tool shows the group absent; the branch tool shows it:

```text
$ python ...\base\pe_census.py ...\fixtures\delay-graphics\fixture.dll | Select-String -Pattern 'd3d12|CreateDevice|delay_imported'
imported_dlls: 1; delay_imported_dlls: 1
== d3d12 / xg / bvh imports ==
$ python tools/pe_census.py ...\fixtures\delay-graphics\fixture.dll | Select-String -Pattern 'd3d12|CreateDevice|delay_imported'
imported_dlls: 1; delay_imported_dlls: 1
== d3d12 / xg / bvh imports ==
[d3d12.dll] (delay)
  CreateDevice
```

## Static output is unchanged

The pre-change tool was read from `upstream/master` (blob SHA-256
`28b788eedd757c463dac4b347ea22c9d33da73bd803cdfaef471840a7ffb2e83`) and both
tools were run against the same static and ordinal fixture bytes. The `base`
directory also holds an unchanged copy of `tools/cli_utf8.py`, because
`pe_census.py` imports it.

```powershell
python -c "import subprocess, sys; from pathlib import Path; root = Path(sys.argv[1]); base = root / 'base' / 'pe_census.py'; fixtures = {'static': root / 'fixtures' / 'static' / 'fixture.dll', 'ordinal': root / 'fixtures' / 'ordinal' / 'fixture.dll'}; [print(f'{name} {label}: old_exit={old.returncode} new_exit={new.returncode} stdout_identical={old.stdout == new.stdout} stderr_identical={old.stderr == new.stderr} bytes={len(new.stdout)}') for name, fixture in fixtures.items() for label, extra in (('default', []), ('full', ['--full'])) for old in [subprocess.run([sys.executable, str(base), str(fixture), *extra], capture_output=True)] for new in [subprocess.run([sys.executable, 'tools/pe_census.py', str(fixture), *extra], capture_output=True)]]" "$env:TEMP\pe911"
```

```text
static default: old_exit=0 new_exit=0 stdout_identical=True stderr_identical=True bytes=386
static full: old_exit=0 new_exit=0 stdout_identical=True stderr_identical=True bytes=455
ordinal default: old_exit=0 new_exit=0 stdout_identical=True stderr_identical=True bytes=387
ordinal full: old_exit=0 new_exit=0 stdout_identical=True stderr_identical=True bytes=448
```

A byte diff of the captured base and branch output is empty and exits 0 for all
four cases:

```text
diff static.default exit=0
diff static.full exit=0
diff ordinal.default exit=0
diff ordinal.full exit=0
```

## Coverage gate

Every test that imports the shared fixture builder still passes:

```text
$ python tools/tool-coverage.test.py
...
PASS     pe_census.test.py: 6 test(s) in 0.49s
...
tool-coverage: 31 tool(s): 28 covered, 3 allowlisted; 23 Python test file(s) ran, 23 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

## Evidence gates

```powershell
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1 -Check -Strict
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```
