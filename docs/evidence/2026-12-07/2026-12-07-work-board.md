command: python tools/work-board.test.py; python tools/work-board.py --help; python tools/work-board.py --check --input C:\Users\Usuario\AppData\Local\Temp\opencode\work-board-fixture.json; python tools/work-board.py --write --dry-run --input C:\Users\Usuario\AppData\Local\Temp\opencode\work-board-fixture.json; python tools/tool-coverage.test.py; python tools/citation-check.py; python tools/anchor-check.py; python tools/payload-guard.py --diff-from upstream/master; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; git diff --check; git diff --cached --check
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; Python 3.14.5; no GPU workload and no title launch
result: `tools/work-board.py` classifies open issues into available, claimed, needs-live, blocked and other, renders the #586 body with an offline table plus claimed/live/blocked groups, and updates it through `gh issue edit --body-file`; the fixture tests are red-first then green, the offline gates are clean, and the live `gh` run is UNVERIFIED because this machine has no authenticated `gh`
title: Generate the available-work board instead of retyping it (#987, claim #1407)

# Generate the available-work board instead of retyping it (#987, claim #1407)

`tools/work-board.py` is new. The pure functions parse the `gh issue list`
payload shape, classify each open issue, and render both the `--check` report
and the #586 body. The thin `GitHub` class runs `gh api --paginate` for the
open issues and `gh issue edit --body-file` for the update. `--input` reads a
fixture file, which is the offline path the tests use; `--repo` defaults to
`Nixitov/Riptide-Native` and honours `GITHUB_REPOSITORY`, like
`tools/claim-conflicts.py`.

Classification order is `claimed` (claim label, `[claim]` title or assignee),
then `blocked`, `needs-live`, `available`, then `other`. That makes an
`available` issue with an assignee claimed, and a `[claim]` title without the
label claimed. A missing `Size:` field prints `?` instead of guessing.

## Red first

The test was written before the tool. Its first run failed because
`tools/work-board.py` did not exist:

```text
$ python tools/work-board.test.py
Traceback (most recent call last):
  File "...\tools\work-board.test.py", line 25, in <module>
    _spec.loader.exec_module(_mod)
  File "...\importlib\_bootstrap_external.py", line 950, in get_data
    with _io.FileIO(path, 'r') as file:
FileNotFoundError: [Errno 2] No such file or directory: '...\tools\work-board.py'
```

The first implementation run then failed six tests for the reasons the tests
name: the CRLF `Size:` line, the empty-object PR marker, and the exact
`[claim]` title row (excerpt):

```text
$ python tools/work-board.test.py
FAIL: test_pull_requests_are_not_issues
  AssertionError: 999 unexpectedly found in [101, 102, 103, 104, 105, 106, 107, 999]
FAIL: test_size_comes_from_the_body_and_is_uppercased
  AssertionError: '?' != 'XL'
FAIL: test_check_reads_a_fixture_without_the_network
  available #101 [?] docs: fix a typo
FAIL: test_write_dry_run_prints_the_body_without_editing
  | #101 | ? | docs: fix a typo |
FAIL: test_board_body_is_exact
  | #101 | ? | docs: fix a typo |
FAIL: test_check_report_is_exact
  claimed #103 [M] [claim] docs: claimed by title
FAILED (failures=6)
```

The independent review then found one blocking safety bug: `--input ""`
bypassed the `--write` dry-run guard because both checks used truthiness.
The regression test was run against the old checks first:

```text
$ python tools/work-board.test.py CliTest.test_write_with_empty_input_is_refused_without_network
F
...
  File "...\tools\work-board.py", line 409, in main
    payloads = github.open_issues()
AssertionError: live issue read
Ran 1 test in 0.001s
FAILED (failures=1)
```

Both checks now use `args.input is not None`, and `read_input("")` refuses an
empty path. The test passes with the fix.

## Green

```text
$ python tools/work-board.test.py
..............
----------------------------------------------------------------------
Ran 14 tests in 0.005s

OK
```

## Fixture classification

The fixture has one issue per class, an `available` issue with an assignee,
a `[claim]` title without the label, a `blocked` issue that is also
`available`, and a `needs-live` issue that is also `available`:

```text
$ python tools/work-board.py --check --input C:\Users\Usuario\AppData\Local\Temp\opencode\work-board-fixture.json
work-board: 7 open issue(s): available=1 claimed=3 needs-live=1 blocked=1 other=1
available #101 [S] docs: fix a typo
claimed #102 [M] fix: claimed by label
claimed #103 [M] [claim] docs: claimed by title
claimed #104 [L] feat: claimed by assignee
needs-live #105 [M] research: needs the title
blocked #106 [S] refactor: blocked on #500
other #107 [?] chore: no class
```

`--write --dry-run` on the same fixture printed the body with one offline
row, three claimed rows, one live row and one blocked row, and did not call
`gh`. `--write --input` without `--dry-run` is refused with exit 2, so a
fixture cannot edit the real board by accident.

## Offline gates

```text
$ python tools/tool-coverage.test.py
COVERED  work-board.py -> work-board.test.py
PASS     work-board.test.py: 14 test(s) in 0.10s
tool-coverage: 40 tool(s): 37 covered, 3 allowlisted; 32 Python test file(s) ran, 32 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)

$ python tools/citation-check.py
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 451 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 5 path(s); 0 problem(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 383 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ git diff --check
(exit 0)

$ git diff --cached --check
(exit 0)
```

The `--help` run printed the two required modes and the optional `--dry-run`,
`--input`, `--repo` and `--issue` arguments.

## Live gh path (UNVERIFIED)

This machine has no authenticated `gh`; the live read and write were not run.
The exact commands to verify on a machine with `gh auth login` are:

```text
python tools/work-board.py --check
python tools/work-board.py --write --dry-run
python tools/work-board.py --write
```

The read is `gh api --paginate
repos/Nixitov/Riptide-Native/issues?state=open&per_page=100`; pull requests in
that response are dropped. The write is `gh issue edit 586 --repo
Nixitov/Riptide-Native --body-file <temporary-file>` with LF endings. The
issue text is treated as data: it is never passed through a shell.

## Review

An independent reviewer checked the working tree before the first commit. It
found one blocking safety issue: `--input ""` bypassed the `--write` dry-run
guard through a truthiness check, so a script with an unset fixture variable
could edit #586. It also raised two minor table/test gaps and noted the #586
preamble/footer could not be compared locally.

The guard now tests `args.input is not None`, `read_input("")` refuses an empty
path, and the regression test was red first (it reached `github.open_issues()`)
then green. `table_cell` now escapes backslashes before pipes and preserves
internal spacing; tests cover conflicting labels and a missing `Size` row.
The preamble, live heading and footer are copied from the #586 body fetched
read-only through the GitHub MCP; their pre-existing wording was kept and is
not new text authored by the generator. The stale "native lane holds
#483/#499" sentence was dropped because #500 has landed.

Re-review verdict: **PASS**. The reviewer reran the suite and the guard, table,
precedence, missing-size and stdin checks. Two non-blocking notes remain: a
pipe inside a code span is escaped to keep the table intact, which can show a
backslash in some renderers, and stdin uses `errors="replace"` where the file
path is strict. The pre-existing #586 doc link and one-instance wording stay
for a separate board-copy issue; the generator refreshes counts and rows, not
the board's prose.

## Scope

Changed:

- `tools/work-board.py` (new tool)
- `tools/work-board.test.py` (new fixture tests)
- `CONTRIBUTING.md` (one request to run `--check`, and `--write` for the board)
- `docs/evidence/2026-12-07/2026-12-07-work-board.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No other tool changed, no issue body or label was edited, and no title or GPU
workload was started.
