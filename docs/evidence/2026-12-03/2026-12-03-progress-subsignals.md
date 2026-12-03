command: python3 tools/progress.py --snapshot-date 2026-12-03 && python3 tools/progress.py --snapshot-date 2026-12-03 --check && python3 tools/progress.test.py
date: 2026-12-03
host: WSL/Linux; Python 3 stdlib; no GPU, no title
result: check up to date; 16 tests pass; SVG renders N0/N1/N2/N3 detail lines and README carries the same one-line Details fallback. `test_absent_details_are_byte_identical_to_the_old_contract` covers a STATUS block with no `[progress.detail]`; `test_overlong_detail_is_named` covers the 65-character hard error.

# README progress: descriptive sub-signals (#360)

`docs/STATUS.md` now carries:

```toml
[progress.detail]
N0 = "boot · real device and queues"
N1 = "page model · budget conformance"
N2 = "page-pool registration · overlap contract"
N3 = "53 PSOs · 3 containers rebuilt · storage read"
```

The generated SVG puts each string under its milestone state in a muted 18 px line.
The text fallback appends one `Details:` line. `done/7`, the percentage, and the
done/partial/not-started counts are untouched.

Validation is hard:

- unknown detail key -> named error;
- empty/newline/non-string -> named error;
- over 64 characters -> named error;
- absent table -> no detail line and the previous output contract.

```text
python3 tools/progress.py --snapshot-date 2026-12-03 --check
progress: up to date

python3 tools/progress.test.py
Ran 16 tests in 0.002s
OK
```

The SVG remains 640x480 and scales to 360 px; long details above 52 characters are
fitted with `textLength` rather than shrinking the font. `pwsh` is not installed in
this WSL checkout, so `tools/evidence-index.ps1 -Check` was not run locally; the file
and index entry are included for the Windows/CI check.
