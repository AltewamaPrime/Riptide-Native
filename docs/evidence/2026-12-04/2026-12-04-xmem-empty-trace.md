command: python tools/analyze_xmem_trace.test.py -v
date: 2026-12-04
host: Windows 11 x64; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: A run-only trace exits 0 with `calls: 0 frames: none`, a call-only trace exits 2 with `error: missing run record`, the 7 tool tests pass, and a non-empty trace's output is byte-identical to upstream/master.
title: Empty XMem trace summaries (#815, claim #828)

# Empty XMem trace summaries (#815, claim #828)

`tools/analyze_xmem_trace.load` already returned `run = None` and an empty
`calls` list, but `main` assumed both were populated. A run-only trace failed
on `min()` over the empty frame list; a trace with calls but no run header
failed on `run.get`. Both exited 1 with a traceback.

The fix at `tools/analyze_xmem_trace.py:37-44` checks for the missing run
record first and returns 2 with `error: missing run record` on stderr. It
selects `frames: none` when `calls` is empty and otherwise keeps the original
`min() .. max()` line. No analysis or output section was added.

## Before

Synthetic inputs (UTF-8, one JSON object per line):

```text
run-only.jsonl:  {"schema":1,"layer":"x"}
call-only.jsonl: {"fn":"XMemVirtualAlloc","seq":1,"frame":0}
```

Running the upstream/master tool:

```text
$ python tools/analyze_xmem_trace.py run-only.jsonl
...
ValueError: min() iterable argument is empty
exit 1

$ python tools/analyze_xmem_trace.py call-only.jsonl
...
AttributeError: 'NoneType' object has no attribute 'get'
exit 1
```

## After

```text
$ python tools/analyze_xmem_trace.py run-only.jsonl
== run ==
date: None
layer: x
...
calls: 0 frames: none
frame 0 calls: 0
exit 0

$ python tools/analyze_xmem_trace.py call-only.jsonl
error: missing run record
exit 2
```

## Tests

`tools/analyze_xmem_trace.test.py` gained two CLI tests:

- `test_run_only_reports_zero_calls_without_a_frame_range`
- `test_missing_run_record_is_a_named_error`

Both failed against the unmodified tool (`ValueError` and `AttributeError`)
before the fix. The full file:

```powershell
python tools/analyze_xmem_trace.test.py -v
```

```text
Ran 7 tests in 0.303s

OK
exit 0
```

The five pre-existing tests still pass.

## Non-empty output is unchanged

A synthetic six-call trace was run through `git show upstream/master:tools/analyze_xmem_trace.py`
and through the fixed tool. Both exited 0 and the two stdout files had the same
SHA-256:

```text
D9429D380F445C7216D0A63760AFBB8754DD9D4A90C732353D0B77EAA2635C2B
```

`git diff --no-index --exit-code baseline.out fixed.out` exited 0.

## Coverage gate

```powershell
python tools/tool-coverage.test.py
```

```text
COVERED  analyze_xmem_trace.py -> analyze_xmem_trace.test.py
PASS     analyze_xmem_trace.test.py: 7 test(s) in 0.40s
tool-coverage: 30 tool(s): 26 covered, 4 allowlisted; 22 Python test file(s) ran, 22 reported at least one test, 3 known Windows-only failure(s), 0 failure(s)
exit 0
```

## Evidence gates

Commands run after the commit, with PowerShell 7.6.2:

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-index.ps1 -Check -Strict
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Both exit 0.
