command: python3 tools/status-refresh.py --status docs/STATUS.md --evidence docs/evidence --readme README.md --svg docs/status.svg --snapshot-date 2026-12-04
date: 2026-12-04
host: WSL/Linux; Python 3.14.7; no network; no title
result: A newer counters block updates STATUS presents 22->73 and draws 0->220 and re-renders the README; status-check agrees. With no newer report the tool reports no counter changes and all three files stay byte-identical.
title: Nightly dashboard refreshes STATUS counters (#648)

# Nightly dashboard refreshes STATUS counters (#648)

`.github/workflows/dashboard.yml` now runs `tools/status-refresh.py` between
`dashboard.py` and `progress.py`, with the same `$SNAPSHOT_DATE`; the commit step
checks and stages `docs/STATUS.md`, `README.md` and `docs/status.svg` together.

## Newer report updates STATUS and README

A temporary status/README/SVG copy plus a synthetic `2026-12-04/run.md` with
`presents=73`, `draws=220`, `pso=53`:

```text
$ python3 tools/status-refresh.py --status .../STATUS.md --evidence .../evidence \
    --readme .../README.md --svg .../status.svg --snapshot-date 2026-12-04
status-refresh: .../2026-12-04/run.md: presents: 22 -> 73, draws: 0 -> 220

$ grep -E '^(psos|presents|draws) = ' .../STATUS.md
psos = 53
draws = 220
presents = 73

$ grep -o 'PSOs: 53; draws: 220; presents: 73' .../README.md
PSOs: 53; draws: 220; presents: 73

$ python3 tools/status-check.py --status .../STATUS.md --evidence .../evidence
status-check: counters agree with .../2026-12-04/run.md
```

## No newer report is a byte-identical no-op

Copies of the current STATUS/README/SVG and evidence tree, with the current newest
report:

```text
$ python3 tools/status-refresh.py --status .../STATUS.md --evidence .../evidence \
    --readme .../README.md --svg .../status.svg --snapshot-date 2026-12-03
status-refresh: .../2026-12-03-native-wall-harness-removal-bracket.md: no counter changes

$ sha256sum before vs after
BYTE_IDENTICAL
```

`python3 tools/status-refresh.test.py` passes (5 tests).
