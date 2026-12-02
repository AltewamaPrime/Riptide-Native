command: python3 tools/visual-regressions.py --plan && python3 tools/visual-regressions.py --plan --json && python3 tools/visual-regressions.test.py && python3 tools/capture-report.test.py && cargo +1.98.1 test --locked -p riptide-render --test frame_compare_cli
date: 2026-12-02
host: WSL Kali Linux; Python 3 stdlib; cargo 1.98.1 pinned; no GPU
result: the current empty list plans 0 pairs; both self-test suites pass; frame_compare writes the JSON report and the full loader suite is not involved.

# Visual capture workflow (#249)

Tooling only. No image files entered the repository.

## Plan on the current empty list

```text
pairs: 0
```

```text
[]
```

The plan is ordered by the list; each item carries `id`, `resolution`,
`expected` and `actual`. The default resolution label is `1440p`; `--resolution`
overrides the label. The list remains the authoritative source of paths.

## Self-tests

```text
python3 tools/visual-regressions.test.py
Ran 45 tests in 0.005s
OK

python3 tools/capture-report.test.py
Ran 10 tests in 0.006s
OK
```

## frame_compare JSON

```text
cargo +1.98.1 test --locked -p riptide-render --test frame_compare_cli
running 1 test
test raw_frames_report_one_line_and_use_the_requested_exit_codes ... ok
test result: ok. 1 passed; 0 failed; 0 ignored
```

The test covers an exact match (`psnr_db: null`, `pass: true`), a changed pair
with a threshold (`psnr_db: 0.000000`, `pass: false`), the bbox array, and JSON
escaping of an id containing a quote. The text output and exit codes are
unchanged.

## Empty report directory

```text
python3 tools/capture-report.py --dir <empty-tmp>
compared: 0
exact: 0
within threshold: 0
over threshold: 0
missing: 0
```

## Scope

`tools/visual-regressions.py` gained `--plan`/`--plan --json`; `frame_compare`
gained `--json`/`--id`; `tools/capture-report.py` and its test are new; the CI
Linux job runs the new self-test. `docs/plans/N6-visual-captures.md` records the
capture-root layout and the rule that images never enter the repo. No GPU, title,
network or game data.
