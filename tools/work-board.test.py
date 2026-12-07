#!/usr/bin/env python3
"""Self-tests for tools/work-board.py. Run with python tools/work-board.test.py.

The fixtures cover one issue per class and the two precedence cases #987
names: an issue labelled `available` but assigned is claimed, and a `[claim]`
title without the label is claimed. No test touches the network; the CLI
tests read a fixture file with `--input`.
"""

import contextlib
import importlib.util
import io
import json
import os
import sys
import tempfile
import unittest

_TOOLS = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location(
    "work_board", os.path.join(_TOOLS, "work-board.py")
)
_mod = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = _mod
_spec.loader.exec_module(_mod)


def issue(number, title, labels=(), assignees=(), body="Size: M\n"):
    return {
        "number": number,
        "title": title,
        "body": body,
        "labels": [{"name": label} for label in labels],
        "assignees": [{"login": assignee} for assignee in assignees],
    }


AVAILABLE = issue(
    101,
    "docs: fix a typo",
    labels=["available"],
    body="Owner: unassigned\r\nStatus: available\r\nOffline: yes\r\nSize: S\r\n",
)
CLAIMED_LABEL = issue(
    102, "fix: claimed by label", labels=["claim"], body="Size: M\n"
)
CLAIMED_TITLE = issue(
    103,
    "[claim] docs: claimed by title",
    labels=["available"],
    body="Size: M\n",
)
CLAIMED_ASSIGNED = issue(
    104,
    "feat: claimed by assignee",
    labels=["available"],
    assignees=["someone"],
    body="Size: L\n",
)
NEEDS_LIVE = issue(
    105,
    "research: needs the title",
    labels=["available", "needs-live"],
    body="Size: M\n",
)
BLOCKED = issue(
    106,
    "refactor: blocked on #500",
    labels=["available", "blocked"],
    body="Size: S\n",
)
OTHER = issue(
    107,
    "chore: no class",
    labels=["documentation"],
    body="Owner: unassigned\n",
)

ALL_ISSUES = [
    AVAILABLE,
    CLAIMED_LABEL,
    CLAIMED_TITLE,
    CLAIMED_ASSIGNED,
    NEEDS_LIVE,
    BLOCKED,
    OTHER,
]

EXPECTED_CHECK = """\
work-board: 7 open issue(s): available=1 claimed=3 needs-live=1 blocked=1 other=1
available #101 [S] docs: fix a typo
claimed #102 [M] fix: claimed by label
claimed #103 [M] [claim] docs: claimed by title
claimed #104 [L] feat: claimed by assignee
needs-live #105 [M] research: needs the title
blocked #106 [S] refactor: blocked on #500
other #107 [?] chore: no class
"""

EXPECTED_BODY = """\
Program map (five streams): #1269

# Available work

Open, unowned items. Claim per `docs/agent-process.md`: open a `[claim] <short title>` issue, add the `claim` label, and wait for the acknowledgement before starting. Every item carries scope, acceptance, a stop condition and the evidence that grounds it.

Counts at last refresh: **1 offline**, **1 scheduled/live**, **3 claimed**, **1 blocked**.

## Offline

| # | Size | Title |
| --- | --- | --- |
| #101 | S | docs: fix a typo |

## Claimed

- #102 fix: claimed by label
- #103 [claim] docs: claimed by title
- #104 feat: claimed by assignee

## Live: requires running the title (claim only if you have your own copy)

- #105 research: needs the title

## Blocked

- #106 refactor: blocked on #500

Filter by `available`; live items also carry `needs-live`. They are open to any contributor who has their own copy of the title: build it locally, keep the evidence to logs, counters and hashes, and never commit game data. The one-instance limit applies to the maintainer machine; claim the issue first so two people do not run the same capture. This index is regenerated from open issues; if a number is missing here, filter the label instead.
"""

EXPECTED_EMPTY_BODY = """\
Program map (five streams): #1269

# Available work

Open, unowned items. Claim per `docs/agent-process.md`: open a `[claim] <short title>` issue, add the `claim` label, and wait for the acknowledgement before starting. Every item carries scope, acceptance, a stop condition and the evidence that grounds it.

Counts at last refresh: **0 offline**, **0 scheduled/live**, **0 claimed**, **0 blocked**.

## Offline

| # | Size | Title |
| --- | --- | --- |
| _None._ | | |

## Claimed

_None._

## Live: requires running the title (claim only if you have your own copy)

_None._

## Blocked

_None._

Filter by `available`; live items also carry `needs-live`. They are open to any contributor who has their own copy of the title: build it locally, keep the evidence to logs, counters and hashes, and never commit game data. The one-instance limit applies to the maintainer machine; claim the issue first so two people do not run the same capture. This index is regenerated from open issues; if a number is missing here, filter the label instead.
"""


class ClassifyTest(unittest.TestCase):
    def test_classifies_one_issue_per_class_and_the_two_precedence_cases(self):
        parsed = {item.number: item for item in map(_mod.issue_from_payload, ALL_ISSUES)}
        expected = {
            101: "available",
            102: "claimed",
            103: "claimed",
            104: "claimed",
            105: "needs-live",
            106: "blocked",
            107: "other",
        }
        for number, wanted in expected.items():
            with self.subTest(number=number):
                self.assertEqual(_mod.classify_issue(parsed[number]), wanted)

    def test_size_comes_from_the_body_and_is_uppercased(self):
        self.assertEqual(_mod.size_from_body("Size: M\n"), "M")
        self.assertEqual(_mod.size_from_body("Status: x\r\nSize: xl\r\n"), "XL")
        self.assertEqual(_mod.size_from_body("Owner: unassigned\n"), "?")
        self.assertEqual(_mod.size_from_body(""), "?")

    def test_pull_requests_are_not_issues(self):
        payloads = ALL_ISSUES + [
            {"number": 999, "title": "a pull request", "pull_request": {}}
        ]
        numbers = [item.number for item in _mod.issues_from_payloads(payloads)]
        self.assertNotIn(999, numbers)
        self.assertEqual(len(numbers), len(ALL_ISSUES))

    def test_conflicting_labels_follow_the_documented_order(self):
        blocked_live = issue(
            108,
            "refactor: blocked and live",
            labels=["available", "needs-live", "blocked"],
            body="Size: M\n",
        )
        claimed_blocked = issue(
            109,
            "fix: claimed and blocked",
            labels=["blocked"],
            assignees=["someone"],
            body="Size: S\n",
        )
        self.assertEqual(
            _mod.classify_issue(_mod.issue_from_payload(blocked_live)), "blocked"
        )
        self.assertEqual(
            _mod.classify_issue(_mod.issue_from_payload(claimed_blocked)), "claimed"
        )

    def test_table_cells_escape_backslashes_and_pipes(self):
        self.assertEqual(_mod.table_cell("a | b\nc"), "a \\| b c")
        self.assertEqual(_mod.table_cell(r"a \| b"), r"a \\\| b")
        self.assertEqual(_mod.table_cell("a  b"), "a  b")

    def test_missing_size_is_rendered_as_a_question_mark(self):
        payload = issue(
            201,
            "docs: no size",
            labels=["available"],
            body="Owner: unassigned\n",
        )
        self.assertIn("| #201 | ? | docs: no size |", _mod.render_board([payload]))


class RenderTest(unittest.TestCase):
    def test_check_report_is_exact(self):
        self.assertEqual(_mod.render_check(ALL_ISSUES), EXPECTED_CHECK)

    def test_board_body_is_exact(self):
        self.assertEqual(_mod.render_board(ALL_ISSUES), EXPECTED_BODY)

    def test_empty_board_is_exact(self):
        self.assertEqual(_mod.render_board([]), EXPECTED_EMPTY_BODY)


class LiveWireTest(unittest.TestCase):
    def test_decode_json_reads_concatenated_paginated_arrays(self):
        text = '[{"number": 1}]\n[{"number": 2}]'
        self.assertEqual(
            _mod.decode_json(text, paginate=True),
            [{"number": 1}, {"number": 2}],
        )

    def test_edit_command_uses_body_file_and_repo(self):
        command = _mod.edit_command("owner/repo", 586, "C:/tmp/body.md")
        self.assertEqual(
            command,
            [
                "gh",
                "issue",
                "edit",
                "586",
                "--repo",
                "owner/repo",
                "--body-file",
                "C:/tmp/body.md",
            ],
        )


class ExplodingClient:
    """A client that fails the test if the live path is reached."""

    def open_issues(self):
        raise AssertionError("live issue read")

    def edit_issue(self, number, body):
        raise AssertionError(f"live issue edit #{number}")


class CliTest(unittest.TestCase):
    def write_fixture(self, directory):
        path = os.path.join(directory, "issues.json")
        with open(path, "w", encoding="utf-8") as handle:
            json.dump(ALL_ISSUES, handle)
        return path

    def test_check_reads_a_fixture_without_the_network(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_fixture(directory)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                code = _mod.main(["--check", "--input", path])
        self.assertEqual(code, 0)
        self.assertEqual(output.getvalue(), EXPECTED_CHECK)

    def test_write_dry_run_prints_the_body_without_editing(self):
        with tempfile.TemporaryDirectory() as directory:
            path = self.write_fixture(directory)
            output = io.StringIO()
            with contextlib.redirect_stdout(output):
                code = _mod.main(["--write", "--dry-run", "--input", path])
        self.assertEqual(code, 0)
        self.assertEqual(output.getvalue(), EXPECTED_BODY)

    def test_write_with_empty_input_is_refused_without_network(self):
        stderr = io.StringIO()
        with contextlib.redirect_stderr(stderr):
            with self.assertRaises(SystemExit) as caught:
                _mod.main(
                    ["--write", "--input", ""],
                    client=ExplodingClient(),
                )
        self.assertEqual(caught.exception.code, 2)
        self.assertIn(
            "--write with --input requires --dry-run",
            stderr.getvalue(),
        )


if __name__ == "__main__":
    unittest.main()
