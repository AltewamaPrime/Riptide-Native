command: python3 tools/status-refresh.test.py && python3 tools/status-refresh.py --snapshot-date 2026-12-03 && python3 tools/status-check.py && python3 tools/progress.py --snapshot-date 2026-12-03 --check
date: 2026-12-03
host: WSL/Linux; Python 3 stdlib; no title, no GPU
result: 4 self-tests pass. The latest wall report changes STATUS/README presents from 0 to 22; status-check agrees and the generated SVG/README are current.

# STATUS/README counter refresh (#451)

`tools/status-refresh.py` selects the newest evidence wall report with a `## Counters` block, updates only the measured `psos`/`presents`/`draws` values in the STATUS progress fence, leaves absent counters untouched, validates the result with `progress.parse_status`, and regenerates the README block and `docs/status.svg`.

The latest report (`2026-12-03-native-wall-harness-removal-bracket.md`) reports:

```text
- pso=absent
- presents=22
- draws=0
```

so `psos` stays 53 and `presents` changes from 0 to 22.

```text
python3 tools/status-refresh.test.py
Ran 4 tests ... OK

python3 tools/status-refresh.py --snapshot-date 2026-12-03
status-refresh: ...native-wall-harness-removal-bracket.md: presents: 0 -> 22

python3 tools/status-check.py
status-check: counters agree with ...native-wall-harness-removal-bracket.md

python3 tools/progress.py --snapshot-date 2026-12-03 --check
progress: up to date
```
