command: bash tools/dashboard-commit.test.sh
date: 2026-12-04
host: Windows 11 x64, Git Bash 5.3.9, git 2.54.0; no network
result: All three dashboard-commit cases pass: reject-once, reject-always with a named failure, and rebase-conflict with the diagnostic and an aborted rebase.
title: Dashboard commit retry script (#744, claim #806)

# Dashboard commit retry script (#744, claim #806)

`.github/workflows/dashboard.yml` now calls `tools/dashboard-commit.sh` instead of
carrying the push-retry loop inline. The script refreshes the generated files,
commits them, and pushes. On a rejected push it rebases onto the remote branch,
re-runs `dashboard.py`, `status-refresh.py` and `progress.py`, re-stages their
output, amends the bot commit, and retries up to three times. Exhaustion exits
with `dashboard-commit: push to origin/master failed after 3 attempts`; a rebase
conflict prints the conflicted paths, aborts the rebase, and exits.

## Case output

```text
$ bash tools/dashboard-commit.test.sh
PASS: reject-once exits 0
PASS: reject-once reports the pushed commit
PASS: reject-once was rejected once
PASS: reject-once reran status-refresh after the rebase and pushed its output
PASS: reject-once reran dashboard.py after the rebase and pushed its output
PASS: reject-once reran progress.py after the rebase and pushed its output
PASS: reject-once ran the three generators twice
PASS: reject-once leaves a clean tree
PASS: reject-always exits non-zero
PASS: reject-always fails with a named error, not a bare bash abort
PASS: reject-always is bounded to three push attempts
PASS: reject-always leaves the remote unchanged
PASS: rebase-conflict exits non-zero
PASS: rebase-conflict starts from a rejected push
PASS: rebase-conflict names the failed rebase
PASS: rebase-conflict prints the conflicted-path diagnostic
PASS: rebase-conflict names the conflicted file
PASS: rebase-conflict prints git status
PASS: rebase-conflict aborts the rebase
PASS: rebase-conflict leaves no rebase in progress
PASS: rebase-conflict leaves the remote at the other commit
PASS: dashboard-commit: 3 cases (reject-once, reject-always, rebase-conflict)
```

The test builds a temporary bare remote and two clones per case and shadows
`python3` with a stub that records each generator call. The remote's
`pre-receive` hook rejects the first push; the reject-always case rejects every
push. The conflict case advances the remote first, so the server rejects the
push as non-fast-forward before the hook and the rebase conflicts. No network or
real remote is used.

`tools/dashboard-commit.test.sh` is the issue-named entry point;
`tools/dashboard-commit.tests.sh` delegates to it because
`tools/tool-coverage.test.py` expects the `foo.tests.sh` sibling for `foo.sh`.
The gate now also counts `.test.sh` as a test file, so the issue-named file is
not mistaken for a second untested tool.

## Workflow and gate checks

```text
$ grep -n "dashboard-commit.sh" .github/workflows/dashboard.yml
36:        run: bash tools/dashboard-commit.sh

$ python -c "import yaml, pathlib; data=yaml.safe_load(pathlib.Path('.github/workflows/dashboard.yml').read_text()); print('jobs:', list(data['jobs'])); print('steps:', [s.get('name') for s in data['jobs']['dashboard']['steps']]); print('permissions:', data['permissions']); print('schedule:', data[True]['schedule'])"
jobs: ['dashboard']
steps: [None, 'Refresh and commit the generated README blocks']
permissions: {'contents': 'write'}
schedule: [{'cron': '23 4 * * *'}]

$ pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing

$ python tools/tool-coverage.test.py --timeout 60
COVERED  dashboard-commit.sh -> dashboard-commit.tests.sh
...
tool-coverage: 30 tool(s): 26 covered, 4 allowlisted; 21 Python test file(s) ran, 21 reported at least one test, 3 known Windows-only failure(s), 0 failure(s)
```
