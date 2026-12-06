command: python tools/tool-coverage.test.py
date: 2026-12-04
host: Windows 11; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: The gate prints one line per tool, runs the real tools/*.test.py loop with a bounded per-file timeout, and exits 0; a temporary untested tool, a temporary Ran 0 tests file, and a temporary slow test each fail by name with exit 1.
title: Tool self-test coverage gate (#742, claim #802)

# Tool self-test coverage gate (#742, claim #802)

`tools/tool-coverage.test.py` enumerates every tool script in `tools/` and
requires its language's test sibling:

| Tool suffix | Required test |
| --- | --- |
| `.py` | `.test.py` |
| `.ps1` | `.tests.ps1` |
| `.sh` | `.tests.sh` |

A tool without a sibling fails as `UNTESTED <tool>`. Every Python test file in
the real `tools/*.test.py` loop then runs in its own subprocess with a timeout
(120 seconds by default, `--timeout` overrides it). A file that reports
`Ran 0 tests` fails as `ZERO-TEST <file>`; a file that names no test at all also
fails. The PowerShell and shell test files are checked for existence here and
run by their own CI steps.

## Allowlist

Each entry is a tool that cannot have an offline matching test. The gate
rejects an empty reason, a missing tool, or an entry whose matching test now
exists, so the list cannot hide a covered tool.

| Tool | Reason |
| --- | --- |
| `claims.ps1` | Needs gh and network access to list and label open claim issues; it has no offline fixture and is not run by CI. |
| `pe_test_fixture.py` | Shared synthetic-PE builder imported by the PE tool tests; it has no CLI and is not a tool itself. |
| `run-bounded-proton.sh` | Needs Proton, Wine, a live title image and a GPU; the offline CI runner cannot exercise it. |
| `wall-lookup.py` | Ships its own `--self-test` mode, which the wall-lookup CI step runs; a separate `.test.py` would duplicate that self-test. |

## Known Windows-only failures

These tests are still executed. Their nonzero exit is reported with the reason
and is not a coverage failure on Windows; Linux CI runs the same loop and fails
on a regression.

| Test | Observed on this host | Reason |
| --- | --- | --- |
| `capture-reference.test.py` | 21 tests, exit 1 | Asserts POSIX `/` paths in diagnostic messages; Windows renders `\`. |
| `tls-boundary-check.test.py` | 4 tests, exit 1 | Its fixtures call `objdump`, which is not on this Windows host; Linux CI installs it. |
| `visual-regressions.test.py` | 46 tests, exit 1 | Asserts POSIX absolute paths such as `/absolute.png` are rejected; Windows path rules differ. |

## Green run

```powershell
python tools/tool-coverage.test.py
```

```text
tool-coverage: checking 29 tool script(s) in tools/
COVERED  analyze_xmem_trace.py -> analyze_xmem_trace.test.py
COVERED  capture-reference.py -> capture-reference.test.py
COVERED  capture-report.py -> capture-report.test.py
ALLOWED  claims.ps1: Needs gh and network access to list and label open claim issues; it has no offline fixture and is not run by CI.
COVERED  dashboard.py -> dashboard.test.py
COVERED  dxil-validate.ps1 -> dxil-validate.tests.ps1
COVERED  dxil-validate.sh -> dxil-validate.tests.sh
COVERED  evidence-check.ps1 -> evidence-check.tests.ps1
COVERED  evidence-index.ps1 -> evidence-index.tests.ps1
COVERED  hle-module-diff.py -> hle-module-diff.test.py
COVERED  measurement-log.py -> measurement-log.test.py
COVERED  memory-report.py -> memory-report.test.py
COVERED  pe_census.py -> pe_census.test.py
COVERED  pe_exports.py -> pe_exports.test.py
ALLOWED  pe_test_fixture.py: Shared synthetic-PE builder imported by the PE tool tests; it has no CLI and is not a tool itself.
COVERED  progress.py -> progress.test.py
ALLOWED  run-bounded-proton.sh: Needs Proton, Wine, a live title image and a GPU; the offline CI runner cannot exercise it.
COVERED  run-bounded.ps1 -> run-bounded.tests.ps1
COVERED  run-wall.py -> run-wall.test.py
COVERED  slot-scan.py -> slot-scan.test.py
COVERED  status-check.py -> status-check.test.py
COVERED  status-refresh.py -> status-refresh.test.py
COVERED  tls-boundary-check.py -> tls-boundary-check.test.py
COVERED  triage.py -> triage.test.py
COVERED  visual-regressions.py -> visual-regressions.test.py
ALLOWED  wall-lookup.py: Ships its own --self-test mode, which the wall-lookup CI step runs; a separate .test.py would duplicate that self-test.
COVERED  wall-probe.py -> wall-probe.test.py
COVERED  xmem-replay-parity.py -> xmem-replay-parity.test.py
COVERED  xmem_trace_to_events.py -> xmem_trace_to_events.test.py
tool-coverage: running 22 Python test file(s)
PASS     analyze_xmem_trace.test.py: 5 test(s) in 0.31s
WINDOWS  capture-reference.test.py: 21 test(s), exit 1; known Windows-only failure (Asserts POSIX '/' paths in diagnostic messages; Windows renders '\'.)
PASS     capture-report.test.py: 17 test(s) in 0.30s
PASS     dashboard.test.py: 2 test(s) in 0.16s
PASS     hle-module-diff.test.py: 1 test(s) in 0.17s
PASS     measurement-log.test.py: 20 test(s) in 4.05s
PASS     memory-report.test.py: 14 test(s) in 2.73s
PASS     pe_census.test.py: 1 test(s) in 0.14s
PASS     pe_exports.test.py: 1 test(s) in 0.14s
PASS     progress.test.py: 16 test(s) in 0.09s
PASS     run-wall.test.py: 20 test(s) in 8.78s
PASS     schema-drift.test.py: 3 test(s) in 0.06s
PASS     slot-scan.test.py: 9 test(s) in 1.13s
PASS     status-check.test.py: 7 test(s) in 0.65s
PASS     status-refresh.test.py: 5 test(s) in 0.11s
WINDOWS  tls-boundary-check.test.py: 4 test(s), exit 1; known Windows-only failure (Its fixtures call objdump, which is not on this Windows host; Linux CI installs it.)
SELF     tool-coverage.test.py: skipped; this gate runs the remaining loop
PASS     triage.test.py: 24 test(s) in 1.23s
WINDOWS  visual-regressions.test.py: 46 test(s), exit 1; known Windows-only failure (Asserts POSIX absolute paths such as /absolute.png are rejected; Windows path rules differ.)
PASS     wall-probe.test.py: 2 test(s) in 0.37s
PASS     xmem-replay-parity.test.py: 15 test(s) in 1.18s
PASS     xmem_trace_to_events.test.py: 2 test(s) in 0.16s
tool-coverage: 29 tool(s): 25 covered, 4 allowlisted; 21 Python test file(s) ran, 21 reported at least one test, 3 known Windows-only failure(s), 0 failure(s)
```

Exit 0.

## Untested tool fails by name

A temporary `tools/zz-untested-synthetic.py` was added, the gate was run, and
the file was removed.

```powershell
$tmp = Join-Path (Resolve-Path tools) 'zz-untested-synthetic.py'
Set-Content -LiteralPath $tmp -Value "#!/usr/bin/env python3`nprint('synthetic tool; no test sibling')`n"
python tools/tool-coverage.test.py
$code = $LASTEXITCODE
Remove-Item -LiteralPath $tmp -Force
```

```text
tool-coverage: checking 30 tool script(s) in tools/
UNTESTED zz-untested-synthetic.py: no zz-untested-synthetic.test.py and no allowlist reason
tool-coverage: running 22 Python test file(s)
tool-coverage: 30 tool(s): 25 covered, 4 allowlisted; 21 Python test file(s) ran, 21 reported at least one test, 3 known Windows-only failure(s), 1 failure(s)
```

Exit 1.

## Ran 0 tests fails by name

A temporary `tools/zz-zero-tests.test.py` with no test methods was added, the
gate was run, and the file was removed.

```powershell
$tmp = Join-Path (Resolve-Path tools) 'zz-zero-tests.test.py'
Set-Content -LiteralPath $tmp -Value "import unittest`n`nif __name__ == '__main__':`n    unittest.main()`n"
python tools/tool-coverage.test.py
$code = $LASTEXITCODE
Remove-Item -LiteralPath $tmp -Force
```

```text
tool-coverage: checking 29 tool script(s) in tools/
tool-coverage: running 23 Python test file(s)
ZERO-TEST zz-zero-tests.test.py: reported 0 tests
tool-coverage: 29 tool(s): 25 covered, 4 allowlisted; 22 Python test file(s) ran, 21 reported at least one test, 3 known Windows-only failure(s), 1 failure(s)
```

Exit 1.

## Timeout is bounded

A temporary `tools/zz-timeout.test.py` slept for 60 seconds. The gate was run
with `--timeout 30`, the slow file failed as `TIMEOUT`, and the file was
removed. The other 21 files still ran and reported their tests.

```powershell
$tmp = Join-Path (Resolve-Path tools) 'zz-timeout.test.py'
Set-Content -LiteralPath $tmp -Value "import time`n`nprint('start', flush=True)`ntime.sleep(60)`nprint('Ran 1 test in 60.000s')`n"
python tools/tool-coverage.test.py --timeout 30
$code = $LASTEXITCODE
Remove-Item -LiteralPath $tmp -Force
```

```text
tool-coverage: checking 29 tool script(s) in tools/
tool-coverage: running 23 Python test file(s)
TIMEOUT  zz-timeout.test.py: exceeded 30s
tool-coverage: 29 tool(s): 25 covered, 4 allowlisted; 22 Python test file(s) ran, 21 reported at least one test, 3 known Windows-only failure(s), 1 failure(s)
```

Exit 1 after 53.8 seconds, so the sleep did not run to completion.

## Evidence gates

Commands run after the commit, with PowerShell 7.6.2:

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
pwsh -NoProfile -File tools/evidence-index.tests.ps1
pwsh -NoProfile -File tools/evidence-check.tests.ps1
python -m py_compile tools/tool-coverage.test.py
git diff --check
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
PASS evidence-index self-test
PASS valid file in default and strict mode
PASS inline command passes compatibility and fails strict
PASS README.md and INDEX.md are skipped
PASS missing command, result and date are named and exit 1
PASS missing directory exits 2
PASS -Changed skips unchanged legacy notes
PASS -Changed fails added and modified invalid entries
PASS -Changed accepts an added or modified valid entry
PASS -Changed with an unknown base exits 2
PASS evidence-check self-test
```

The evidence gates and both self-test scripts exit 0. `py_compile` and
`git diff --check` also exit 0.
