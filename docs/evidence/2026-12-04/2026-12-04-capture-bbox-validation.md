command: python tools/capture-report.test.py
date: 2026-12-04
host: Windows 11; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: Out-of-range bboxes now fail by name and exit 1; null and full-extent bboxes still pass; 20 self-tests and the tool-coverage gate pass.
title: Reject out-of-range capture bbox (#812, claim #820)

# Reject out-of-range capture bbox (#812, claim #820)

`validate_report` in `tools/capture-report.py` now bounds a report `bbox` after the
existing four-integer shape check:

- `0 <= x0 <= x1 <= width`
- `0 <= y0 <= y1 <= height`

`bbox = null` remains valid. The range check runs only when `width` and `height` are
already valid positive integers, so an invalid dimension keeps its own named error and
cannot raise a `TypeError`. This follows the dimension-then-bound order in
`tools/capture-reference.py:122-124`. PSNR, threshold, exactness and summary logic are
unchanged.

## Acceptance matrix

The fixture lives under `target/capture-bbox-acceptance/` with `width = 10`,
`height = 10` and one `[[regression]] id = "a"`. Each case rewrites one report and
runs:

```powershell
python tools/capture-report.py --dir target/capture-bbox-acceptance --list target/capture-bbox-acceptance/list.toml
```

```text
case: reversed-x bbox=[10,0,5,10]
target/capture-bbox-acceptance\a.compare.json: bbox must satisfy 0 <= x0 <= x1 <= width (got x0=10, x1=5, width=10)
compared: 0
exact: 0
within threshold: 0
over threshold: 0
missing: 1
exit: 1
case: negative-x bbox=[-1,0,10,10]
target/capture-bbox-acceptance\a.compare.json: bbox must satisfy 0 <= x0 <= x1 <= width (got x0=-1, x1=10, width=10)
compared: 0
exact: 0
within threshold: 0
over threshold: 0
missing: 1
exit: 1
case: past-width bbox=[0,0,11,10]
target/capture-bbox-acceptance\a.compare.json: bbox must satisfy 0 <= x0 <= x1 <= width (got x0=0, x1=11, width=10)
compared: 0
exact: 0
within threshold: 0
over threshold: 0
missing: 1
exit: 1
case: past-height bbox=[0,0,10,11]
target/capture-bbox-acceptance\a.compare.json: bbox must satisfy 0 <= y0 <= y1 <= height (got y0=0, y1=11, height=10)
compared: 0
exact: 0
within threshold: 0
over threshold: 0
missing: 1
exit: 1
case: null bbox=
compared: 1
exact: 1
within threshold: 0
over threshold: 0
missing: 0
exit: 0
case: full-extent bbox=[0,0,10,10]
compared: 1
exact: 0
within threshold: 1
over threshold: 0
missing: 0
exit: 0
```

The four out-of-range boxes each print one named `bbox` error, count the report as
missing and exit 1. The null and full-extent boxes pass and exit 0. The CLI exit
codes are also asserted by `test_cli_rejects_out_of_range_bbox`.

## Self-tests

```powershell
python tools/capture-report.test.py -v
```

```text
test_cli_rejects_out_of_range_bbox (__main__.ErrorTest.test_cli_rejects_out_of_range_bbox) ... ok
test_null_and_full_extent_bbox_are_accepted (__main__.ErrorTest.test_null_and_full_extent_bbox_are_accepted) ... ok
test_out_of_range_bbox_is_rejected (__main__.ErrorTest.test_out_of_range_bbox_is_rejected) ... ok

----------------------------------------------------------------------
Ran 20 tests in 0.502s

OK
```

`test_out_of_range_bbox_is_rejected` covers all four negative boxes at the
`build_report` level. `test_null_and_full_extent_bbox_are_accepted` covers
`bbox = null` and `[0, 0, 10, 10]`.

## Coverage gate

```powershell
python tools/tool-coverage.test.py
```

```text
COVERED  capture-report.py -> capture-report.test.py
PASS     capture-report.test.py: 20 test(s) in 0.61s
tool-coverage: 30 tool(s): 26 covered, 4 allowlisted; 22 Python test file(s) ran, 22 reported at least one test, 3 known Windows-only failure(s), 0 failure(s)
```

Exit 0. The omitted rows are the other tools and test files; the three known
Windows-only failures are the pre-existing ones recorded in
`docs/evidence/2026-12-04/2026-12-04-tool-coverage.md`.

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
