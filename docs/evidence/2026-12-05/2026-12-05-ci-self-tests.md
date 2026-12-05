command: pwsh -NoProfile -File tools/claims.tests.ps1; pwsh -NoProfile -File tools/run-bounded.tests.ps1; bash tools/dashboard-commit.test.sh
date: 2026-12-05
host: Windows 11 Pro; PowerShell 7.6.2 and Windows PowerShell 5.1.26100.8115; Python 3.14.5; WSL2 Kali Linux Python 3.14.7 and Git 2.53.0; no GPU; no title
result: ci.yml runs the claims and run-bounded PowerShell self-tests on Windows and the dashboard-commit bash self-test on Linux; all three exit 0, a broken expected message fails the claims step, and tool-coverage still exits 0.
title: Run the claims, run-bounded and dashboard-commit self-tests in CI (#902, claim #903)

# Run the claims, run-bounded and dashboard-commit self-tests in CI (#902, claim #903)

`tools/claims.tests.ps1`, `tools/run-bounded.tests.ps1`, and
`tools/dashboard-commit.test.sh` existed but no workflow executed them. The
dashboard test was named only in a comment in `dashboard.yml`, which runs on
pushes to master, on a schedule, and on manual dispatch, but not on pull
requests.

`ci.yml` now runs each file as its own step. The Windows job runs the two
PowerShell tests next to the existing PowerShell self-tests, and the Linux job
runs the bash test after the DXIL bash self-test. Pull requests therefore cover
all three. The tests are not folded into `tools/tool-coverage.test.py`, and the
gate does not invoke `pwsh`.

## CI steps

```yaml
# Windows job, after the existing PowerShell self-tests
- name: Self-test claims
  shell: pwsh
  run: ./tools/claims.tests.ps1

- name: Self-test run-bounded
  shell: pwsh
  run: ./tools/run-bounded.tests.ps1

# Linux job, after the existing DXIL bash self-test
- name: Self-test dashboard-commit
  run: bash tools/dashboard-commit.test.sh
```

`git diff --numstat -- .github/workflows/ci.yml` reports `11 0`: 11 lines
added, 0 removed. The trigger, `paths-ignore` list, and every existing step are
unchanged.

## Windows, claims

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\claims.tests.ps1
```

```text
PASS: claims.ps1 lists all 31 claims, every gh issue list call carries --limit 200, a fresh title-only queue yields 31 parseable JSON issues, and each run edits exactly one title-only claim.
```

Exit 0. The same file passes under Windows PowerShell 5.1.26100.8115 with
`powershell.exe -NoProfile -ExecutionPolicy Bypass -File .\tools\claims.tests.ps1`,
exit 0. The test replaces `PATH` with a temporary fake `gh`, so it needs no
network and no real `gh` binary.

## Windows, run-bounded

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\run-bounded.tests.ps1
```

```text
PASS run-bounded self-test
```

Exit 0. Every case uses `-ValidateOnly` with a synthetic executable, so no Rust
build, title executable, or game file is involved.

## Linux, dashboard-commit

The Windows host has only the WindowsApps `bash` stub, so the POSIX test ran
under WSL2 Kali Linux, the same bash test the new `ubuntu-latest` step runs.

```bash
cd /mnt/c/Users/Usuario/.local/share/opencode/worktree/e1240148c0a407295c60373ecfdd7f06b713d925/ci-902-self-tests
bash tools/dashboard-commit.test.sh
```

```text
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

Exit 0. The test builds throwaway bare remotes and clones under `mktemp -d`,
shadows `python3`, and uses no network. The new Linux CI step ran the same test
on `ubuntu-latest`; run 47477609666 passed both the `windows` and `linux` jobs.

## Negative check

The expected label edit in `tools/claims.tests.ps1` was temporarily changed:

```diff
-    if ($editLines[0] -ne 'issue edit 131 --add-label claim') {
+    if ($editLines[0] -ne 'issue edit 131 --add-label claim-broken') {
```

The new Windows step command then failed:

```text
Exception: ...\tools\claims.tests.ps1:77
Line |
  77 |         throw "Unexpected label edit: $($editLines[0])"
     |         ~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~~
     | Unexpected label edit: issue edit 131 --add-label claim
```

Exit 1. The line was restored, `git diff -- tools/claims.tests.ps1` is empty,
and the same command exits 0 again with the PASS line above. No broken assertion
is committed.

## Existing steps and tool coverage

```powershell
python tools\tool-coverage.test.py
```

```text
tool-coverage: 31 tool(s): 28 covered, 3 allowlisted; 23 Python test file(s) ran, 23 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Exit 0. `tools/tool-coverage.test.py`, every tool script, and every tool test
file are unchanged. The new steps add execution only; no step has
`continue-on-error`, and no case is skipped.

## Evidence gates

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-index.ps1 -Check -Strict
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-check.ps1 -Path .\docs\evidence\2026-12-05 -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 5 evidence files in strict mode; 0 missing
```

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File .\tools\evidence-check.ps1 -Changed upstream/master -Strict
```

```text
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Exit 0 for all three. CI runs the same changed-evidence gate against
`origin/master`, which is `Nixitov/Riptide-Native` in the workflow checkout.

## Scoped change

The change touches `.github/workflows/ci.yml`, this evidence file, and the
regenerated `docs/evidence/INDEX.md`. No tool, test, path filter, or existing
workflow step changes.
