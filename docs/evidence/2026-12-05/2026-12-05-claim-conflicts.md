command: python tools/claim-conflicts.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: The offline self-test reproduces the #936/#909 conflict and the #935 no-close case, covers match, unclaimed and --allow, and the tool is auto-covered by the tool gate.
title: Flag a PR that closes an issue claimed by someone else (#957, claim #959)

# 2026-12-05: flag a PR that closes an issue claimed by someone else (#957, claim #959)

`tools/claim-conflicts.py` complements `tools/claims.ps1` (which lists claims) and
`.github/workflows/claim-label.yml` (which derives the label from a `[claim]`
title). It resolves the issues a PR says it closes with `Closes`, `Fixes` or
`Resolves`, then compares the claim owner with the PR author.

A closing issue is claimed when it carries the `claim` label, its title starts
with `[claim]`, or it has an assignee. The owner is the first assignee, falling
back to the `Owner:` field in the issue body. A claimed issue with no owner fails
closed as `claim=unknown`. An issue with none of those signals is `unclaimed`
and closing it is `OK`. A PR with no closing reference prints `NO-CLOSE`.

`--pr <n>` is a report and exits 0. `--check` is the gate: it exits 1 when any
row is `CONFLICT` or `NO-CLOSE`. `--allow <pr>` keeps the row visible with an
`allowed` suffix but does not fail on it, for a maintainer hand-off. All GitHub
access goes through `gh api`; the parser and verdict are pure functions, so the
self-test uses fixture payloads only and makes no network call.

## Fixture rows

The fixtures use the real 2026-12-05 shapes. #936 closed #909, which was assigned
to @ashishdhillon and held through claim #921. #955 closed #950, which already
carried the `claim` label (the competing PR #954 closes the same issue). #935 is
the merged PR with no closing reference. The match, unclaimed and allow fixtures
are synthetic.

```text
#935 NO-CLOSE author=@AltewamaPrime
#936 closes #909 claim=@ashishdhillon author=@AltewamaPrime CONFLICT
#955 closes #950 claim=unknown author=@AltewamaPrime CONFLICT
#970 closes #42 claim=@same-user author=@same-user OK
#971 closes #77 claim=unclaimed author=@someone OK
#955 closes #950 claim=unknown author=@AltewamaPrime CONFLICT allowed
```

## Offline self-test

Command:

```powershell
python tools/claim-conflicts.test.py
```

```text
...........
----------------------------------------------------------------------
Ran 13 tests in 0.001s

OK
```

Result: exit 0. The test asserts the exact text of every row above and the
`main()` exit code: 1 for the `--check` failure set, 0 when `--allow 955`
covers the only failure, and 0 for the `--pr` report.

## Tool coverage

Command:

```powershell
python tools/tool-coverage.test.py
```

Relevant excerpt (the full run names all 33 tools; filter `claim-conflicts|^tool-coverage:`):

```text
tool-coverage: checking 33 tool script(s) in tools/
COVERED  claim-conflicts.py -> claim-conflicts.test.py
tool-coverage: running 26 Python test file(s)
PASS     claim-conflicts.test.py: 13 test(s) in 0.10s
tool-coverage: 33 tool(s): 30 covered, 3 allowlisted; 25 Python test file(s) ran, 25 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Result: exit 0. The gate discovers `tools/claim-conflicts.test.py` automatically,
so `tools/tool-coverage.test.py` needs no explicit entry.

## CI wiring

`.github/workflows/ci.yml` runs the check in the `linux` job:

```yaml
      - name: Check claim conflicts
        continue-on-error: true
        env:
          GH_TOKEN: ${{ github.token }}
        run: python3 tools/claim-conflicts.py --check --repo "${{ github.repository }}"
```

The step is advisory at first because `--check` audits every open PR, so one
unrelated PR can make it exit 1. `continue-on-error: true` keeps the result
visible without blocking this PR. The workflow grants `issues: read` and
`pull-requests: read` for the token. As with any `pull_request` workflow change,
the new step starts running from the base branch after this PR merges; the
existing jobs still run on the PR itself.

## Evidence gates

Command:

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-index.ps1 -Check -Strict
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Result: exit 0 for both.

## Scoped change

```text
.github/workflows/ci.yml
CONTRIBUTING.md
docs/evidence/2026-12-05/2026-12-05-claim-conflicts.md
docs/evidence/INDEX.md
tools/claim-conflicts.py
tools/claim-conflicts.test.py
```

No Rust source, claim protocol, `claim-label.yml` or issue mutation is part of
this change.
