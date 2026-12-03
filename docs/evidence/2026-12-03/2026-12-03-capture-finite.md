command: python3 tools/capture-reference.test.py && python3 tools/capture-reference.py --captures /tmp/rt_f3 --list /tmp/rt_f3/c.toml --out /tmp/rt_f3/ref.json
date: 2026-12-03
host: WSL/Linux; Python 3 stdlib; synthetic PNG/comparison fixtures; no title, no GPU
result: 11 tests pass. A `threshold_db = nan` or `inf` list exits 2 with `threshold_db must be finite`; no manifest is written. The JSON writer uses `allow_nan=False` and a non-finite comparison PSNR is rejected as a named fixture error.

# capture-reference finite thresholds (#404)

`_number` now requires `math.isfinite`, `_compare` rejects a non-finite `psnr_db`, and the manifest writer passes `allow_nan=False`. The CLI validates the list before writing, so a failed threshold leaves no output file.

```text
python3 tools/capture-reference.test.py
Ran 11 tests ... OK

python3 tools/capture-reference.py --captures /tmp/rt_f3 --list /tmp/rt_f3/c.toml --out /tmp/rt_f3/ref.json
capture-reference: threshold_db must be finite
exit=2
no output file
```
