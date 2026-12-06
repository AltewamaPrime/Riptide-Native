command: python tools/stale-claims.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: The offline self-test covers a closed parent (STALE), an open parent (OK), no reference (UNKNOWN), a merged PR and the --check exit codes; today's live check has 20 STALE rows and exits 1.
title: Flag a claim whose parent issue is already closed (#962, claim #963)

# 2026-12-05: flag a claim whose parent issue is already closed (#962, claim #963)

`tools/stale-claims.py` complements `tools/claims.ps1` (which lists the open
claims) and `tools/claim-conflicts.py` (which checks the PR that closes a
claim). Claims are supposed to be closed when the slice lands; when the parent
closes first, the claim is left open. The tool reports those rows and never
closes anything.

A claim is an open issue carrying the `claim` label or a title starting with
`[claim]`. Its parent is any issue or PR number it names in the title or body:
`#123` in the title, `Closes #123` / `Refs #123` in the body, or a bare `#123`
in prose. A closed or merged parent is `STALE`; an open parent is `OK`; a claim
that names no reference, or a reference that cannot be read, is `UNKNOWN`. An
unmatched claim is never a silent `OK`. A reference that turns out to be a pull
request is resolved through the pulls endpoint, so a merged PR reports
`merged`. `--check` exits 1 only on `STALE`. `--json` prints the same rows for
machine use.

All GitHub reads go through `gh api`; the parser and the verdict are pure
functions, so the self-test uses fixture payloads only and makes no network
call. The tool has no write path: it only fetches the open issue list, an
issue, and a pull. It exposes no code that can close or edit an issue.

## Fixture rows

The fixtures use the real 2026-12-05 shapes. #933 stayed open after its parent
#914 closed; #963's parent #962 is still open; #962 cites the nine claims that
were closed by hand. A synthetic claim with no `#N` is the UNKNOWN-by-absence
case. A merged pull reference and a missing reference are also covered.

```text
#921 -> - none UNKNOWN
#933 -> #914 closed STALE
#963 -> #962 open OK
#933 -> #914 merged STALE
#933 -> #914 unknown UNKNOWN
#700 -> #699 closed STALE
#962 -> #933 closed STALE
#962 -> #959 closed STALE
```

## Offline self-test

Command:

```powershell
python tools/stale-claims.test.py
```

```text
..................................
----------------------------------------------------------------------
Ran 34 tests in 0.002s

OK
```

Result: exit 0. The test asserts the exact row text and the `main()` exit code:
1 with a `STALE` row, 0 when every row is `OK` or `UNKNOWN`, and 1 for
`--check --json` with a stale row. It also covers title, `Closes`/`Refs`,
`Related` and prose references, a merged pull, a missing reference, the
no-reference UNKNOWN case, a title-only claim with no label, a round trip with
nine closed history references, and a qualified `other/repo#N` that must not be
resolved locally.

## Live `--check`

The session rule for this session forbids running `gh` directly. The open claim
set was read from `Nixitov/Riptide-Native` with the GitHub MCP on 2026-12-05 and
passed to the tool's `--check` path through a read-only snapshot client. The
snapshot holds the fields the parser reads (number, title, body, labels) for the
16 open claim issues at capture time, including #962 (the maintainer added the
`claim` label) and #967; #774 closed after the first capture and is absent. The
body keeps only the lines that contain a `#N` reference. A qualified
`other/repo#N` is not a local parent; it is dropped before parsing.

```text
#52 -> #31 closed STALE
#52 -> #34 closed STALE
#52 -> #37 closed STALE
#52 -> #13 closed STALE
#52 -> #45 closed STALE
#52 -> #12 closed STALE
#632 -> #581 open OK
#632 -> #586 open OK
#654 -> #652 open OK
#654 -> #584 open OK
#654 -> #586 open OK
#666 -> #665 open OK
#666 -> #586 open OK
#694 -> #693 open OK
#694 -> #246 closed STALE
#694 -> #517 closed STALE
#694 -> #586 open OK
#713 -> #453 open OK
#771 -> #740 open OK
#771 -> #586 open OK
#772 -> #758 open OK
#772 -> #586 open OK
#792 -> #741 open OK
#792 -> #735 open OK
#824 -> #814 open OK
#824 -> #735 open OK
#868 -> #734 open OK
#868 -> #500 open OK
#868 -> #794 open OK
#868 -> #735 open OK
#921 -> #909 open OK
#950 -> #935 closed STALE
#950 -> #939 closed STALE
#950 -> #941 closed STALE
#950 -> #929 open OK
#962 -> #933 closed STALE
#962 -> #934 closed STALE
#962 -> #940 closed STALE
#962 -> #945 closed STALE
#962 -> #946 closed STALE
#962 -> #949 closed STALE
#962 -> #952 closed STALE
#962 -> #956 closed STALE
#962 -> #959 closed STALE
#963 -> #962 open OK
#967 -> #964 open OK
#967 -> #999999 unknown UNKNOWN
#967 -> #963 open OK
```

Result: exit 1, 20 `STALE`, 1 `UNKNOWN`, 27 `OK` (48 rows). The stale claims are
#52 (historical related issues), #694 (historical indirect-execution issues),
#950 (merged PRs mentioned in prose), and #962 (the nine claims closed by hand
that the feature issue cites). #967 names a deliberately nonexistent #999999 in
its example, so that row is `UNKNOWN` and does not gate. This is the full list,
not a trim.

## Tool coverage

Command:

```powershell
python tools/tool-coverage.test.py
```

Relevant excerpt (the full run names all 34 tools; filter
`stale-claims|^tool-coverage:`):

```text
tool-coverage: checking 34 tool script(s) in tools/
COVERED  stale-claims.py -> stale-claims.test.py
tool-coverage: running 27 Python test file(s)
PASS     stale-claims.test.py: 34 test(s) in 0.09s
tool-coverage: 34 tool(s): 31 covered, 3 allowlisted; 26 Python test file(s) ran, 26 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Result: exit 0. The gate discovers `tools/stale-claims.test.py` automatically,
so `tools/tool-coverage.test.py` needs no explicit entry.

## CI wiring

`.github/workflows/ci.yml` runs the check next to the claim-conflict step in
the `linux` job, in the same advisory family:

```yaml
      # Advisory like the conflict check: a claim's parent can close in another
      # lane, so the report is reviewed before anyone closes the claim (#962).
      # The tool never closes anything; --check exits 1 only on a STALE row.
      - name: Check stale claims
        continue-on-error: true
        env:
          GH_TOKEN: ${{ github.token }}
        run: python3 tools/stale-claims.py --check --repo "${{ github.repository }}"
```

`continue-on-error: true` keeps a `STALE` row visible without blocking the PR
while the open claim set is reviewed. The workflow already grants
`issues: read` for the token.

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
docs/evidence/2026-12-05/2026-12-05-stale-claims.md
docs/evidence/INDEX.md
tools/stale-claims.py
tools/stale-claims.test.py
```

No Rust source, claim protocol, `claim-label.yml`, other claim or issue
mutation is part of this change.
