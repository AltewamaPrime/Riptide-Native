"""Self-tests for tools/claim-conflicts.py. Run with python tools/claim-conflicts.test.py.

The fixtures are the real shapes from the 2026-12-05 claim breaches: PR #936
closed #909 while @ashishdhillon held it, and PR #955 closed #950, which already
carried the `claim` label. PR #935 is the no-closing-reference case. No test
touches the network; the fake client returns the payloads below.
"""

import contextlib
import importlib.util
import io
import os
import subprocess
import sys
import unittest
from unittest import mock

_TOOLS = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location(
    "claim_conflicts", os.path.join(_TOOLS, "claim-conflicts.py")
)
_mod = importlib.util.module_from_spec(_spec)
sys.modules[_spec.name] = _mod
_spec.loader.exec_module(_mod)

REPO = "Nixitov/Riptide-Native"

# #936 opened on #909, which was assigned to @ashishdhillon and claimed by
# #921. The closing issue has no `claim` label of its own; the assignee is the
# signal that would have caught it.
PR_936 = {
    "number": 936,
    "user": {"login": "AltewamaPrime"},
    "body": "Closes #909\nRefs #934\n\nThe N3 typed-load writer plan is now historical.",
}
ISSUE_909 = {
    "number": 909,
    "title": "docs(plans): mark N3-typed-load-writer historical and link the ported front end",
    "labels": [{"name": "documentation"}, {"name": "good first issue"}],
    "assignees": [{"login": "ashishdhillon"}],
    "body": "Owner: unassigned\nStatus: available",
}

# #935 merged with no closing reference until the maintainer asked for one.
PR_935 = {
    "number": 935,
    "title": "test(loader): cover acphal shape-context error paths (#914)",
    "user": {"login": "AltewamaPrime"},
    "body": "## Summary\n\nCovers the two untested acphal shape-context error paths.\n\nRefs #914, #933.",
}

# #955 closed #950, which was already claimed (the competing PR #954 closes
# the same issue). The real #950 has the `claim` label but no assignee, so the
# owner is genuinely unknown and the tool fails closed.
PR_955 = {
    "number": 955,
    "user": {"login": "AltewamaPrime"},
    "body": "Closes #950\nRefs #952\n\nAdds .github/PULL_REQUEST_TEMPLATE.md.",
}
ISSUE_950 = {
    "number": 950,
    "title": "docs(github): add a pull-request template with the one-variable and frozen-path checks",
    "labels": [
        {"name": "documentation"},
        {"name": "good first issue"},
        {"name": "claim"},
    ],
    "assignees": [],
    "body": "Owner: unassigned\nStatus: available",
}

# The matching-owner case: the PR author holds the claim.
PR_MATCH = {
    "number": 970,
    "user": {"login": "same-user"},
    "body": "Fixes #42",
}
ISSUE_MATCH = {
    "number": 42,
    "title": "[claim] docs: tidy the tool index",
    "labels": [{"name": "claim"}],
    "assignees": [{"login": "same-user"}],
    "body": "Owner: @same-user\nStatus: active",
}

# Closing an unclaimed issue is not a conflict.
PR_UNCLAIMED = {
    "number": 971,
    "user": {"login": "someone"},
    "body": "Resolves #77",
}
ISSUE_UNCLAIMED = {
    "number": 77,
    "title": "docs: fix a typo",
    "labels": [{"name": "documentation"}],
    "assignees": [],
    "body": "Owner: unassigned\nStatus: available",
}

ALL_PULLS = [PR_935, PR_936, PR_955, PR_MATCH, PR_UNCLAIMED]
ALL_ISSUES = {
    909: ISSUE_909,
    950: ISSUE_950,
    42: ISSUE_MATCH,
    77: ISSUE_UNCLAIMED,
}


class FakeClient:
    """A GitHub client with the fixture payloads and no network."""

    def __init__(self, pulls, issues, missing=()):
        self._pulls = {pull["number"]: pull for pull in pulls}
        self._issues = dict(issues)
        self._missing = set(missing)
        self.pull_calls = []
        self.issue_calls = []

    def pull(self, number):
        self.pull_calls.append(number)
        return self._pulls[number]

    def open_pulls(self):
        return [self._pulls[number] for number in sorted(self._pulls)]

    def issue(self, number):
        self.issue_calls.append(number)
        if number in self._missing:
            raise _mod.NotFound(
                f"error: gh api repos/{REPO}/issues/{number} failed "
                "(exit 1): gh: Not Found (HTTP 404)"
            )
        return self._issues[number]


def run_main(argv, client):
    output = io.StringIO()
    with contextlib.redirect_stdout(output):
        code = _mod.main(argv, client=client)
    return code, output.getvalue().splitlines()


class ParsingTests(unittest.TestCase):
    def test_parses_close_fix_and_resolve(self):
        body = "Closes #12\nfixes #3, resolves #4\nClosed #5\nRefs #7"
        self.assertEqual(
            _mod.parse_closing_issues(body, REPO),
            (12, 3, 4, 5),
        )

    def test_deduplicates_and_ignores_other_repositories(self):
        body = "Closes #12\nFixes #12\nResolves other/repo#8\nCloses Nixitov/Riptide-Native#13"
        self.assertEqual(
            _mod.parse_closing_issues(body, REPO),
            (12, 13),
        )

    def test_no_keyword_means_no_closing_issue(self):
        self.assertEqual(_mod.parse_closing_issues("Refs #7 and #8", REPO), ())

    def test_ignores_a_fenced_code_reference(self):
        body = "Example:\n```text\nCloses #950\n```\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), ())

    def test_ignores_an_inline_code_reference(self):
        self.assertEqual(
            _mod.parse_closing_issues("Use `Closes #950` in the body.\n", REPO),
            (),
        )

    def test_unterminated_fence_does_not_leak_its_content(self):
        body = "Closes #957\n\n```text\nCloses #950\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), (957,))

    def test_fenced_example_does_not_hide_a_real_reference(self):
        body = "Example:\n```\nCloses #950\n```\n\nCloses #957\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), (957,))

    def test_ignores_a_tilde_fenced_code_reference(self):
        body = "~~~\nCloses #950\n~~~\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), ())

    def test_ignores_a_blockquote_fenced_code_reference(self):
        body = "> ~~~\n> Closes #950\n> ~~~\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), ())

    def test_blockquote_fence_ends_with_its_container(self):
        body = "> ```\n> Closes #950\n\nCloses #957\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), (957,))

    def test_fence_removal_separates_the_surrounding_paragraphs(self):
        body = "Use `\n```\ncode\n```\nCloses #957 and `x\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), (957,))

    def test_accepts_a_full_issue_url_for_the_audited_repository(self):
        body = "Closes https://github.com/Nixitov/Riptide-Native/issues/950\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), (950,))

    def test_ignores_a_full_issue_url_for_another_repository(self):
        body = "Closes https://github.com/other/repo/issues/950\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), ())

    def test_ignores_a_full_issue_url_inside_inline_code(self):
        body = "`Closes https://github.com/Nixitov/Riptide-Native/issues/950`\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), ())

    def test_unmatched_backticks_do_not_span_paragraphs(self):
        body = "Use `one.\n\nCloses #957\n\nUse `two.\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), (957,))

    def test_inline_code_can_span_lines_within_a_paragraph(self):
        body = "Use `code\nCloses #950\nmore` here.\n"
        self.assertEqual(_mod.parse_closing_issues(body, REPO), ())

    def test_deduplicates_url_and_short_forms_of_the_same_issue(self):
        body = (
            "Closes https://github.com/Nixitov/Riptide-Native/issues/12\n"
            "Fixes #12\n"
        )
        self.assertEqual(_mod.parse_closing_issues(body, REPO), (12,))


class PayloadTests(unittest.TestCase):
    def test_normalizes_string_and_object_labels_and_assignees(self):
        issue = _mod.issue_from_payload(
            {
                "number": 5,
                "title": "work",
                "labels": ["claim"],
                "assignees": ["@holder"],
                "body": "",
            }
        )
        self.assertEqual(issue.labels, ("claim",))
        self.assertEqual(issue.assignees, ("holder",))
        self.assertEqual(_mod.issue_claim(issue), ("claimed", "holder"))

    def test_owner_field_is_the_fallback(self):
        issue = _mod.issue_from_payload(
            {
                "number": 5,
                "title": "[claim] work",
                "labels": [],
                "assignees": [],
                "body": "Owner: @holder\nStatus: active",
            }
        )
        self.assertEqual(_mod.issue_claim(issue), ("claimed", "holder"))


class DecodeTests(unittest.TestCase):
    def test_decodes_a_single_object(self):
        self.assertEqual(
            _mod.decode_json('{"number": 936}'),
            {"number": 936},
        )

    def test_decodes_concatenated_pagination_pages(self):
        self.assertEqual(
            _mod.decode_json('[{"number": 1}]\n[{"number": 2}]', paginate=True),
            [{"number": 1}, {"number": 2}],
        )


class ApiErrorTests(unittest.TestCase):
    def api(self, returncode, stderr):
        completed = subprocess.CompletedProcess(
            args=["gh", "api"],
            returncode=returncode,
            stdout="",
            stderr=stderr,
        )
        client = _mod.GitHub(REPO)
        with mock.patch.object(_mod.subprocess, "run", return_value=completed):
            return client._api("repos/x/y/issues/999999")

    def test_http_404_becomes_not_found(self):
        with self.assertRaises(_mod.NotFound):
            self.api(1, "gh: Not Found (HTTP 404)\n")

    def test_http_500_stays_a_fatal_error(self):
        with self.assertRaises(SystemExit) as caught:
            self.api(1, "gh: Server Error (HTTP 500)\n")
        self.assertNotIsInstance(caught.exception, _mod.NotFound)
        self.assertEqual(
            caught.exception.code,
            "error: gh api repos/x/y/issues/999999 failed "
            "(exit 1): gh: Server Error (HTTP 500)",
        )


class RowTests(unittest.TestCase):
    def rows(self, pulls, issues=ALL_ISSUES, allowed=()):
        return _mod.evaluate(pulls, issues, frozenset(allowed))

    def test_exact_rows_and_failures(self):
        rows = self.rows(ALL_PULLS)
        self.assertEqual(
            [row.text for row in rows],
            [
                "#935 NO-CLOSE author=@AltewamaPrime",
                "#936 closes #909 claim=@ashishdhillon author=@AltewamaPrime CONFLICT",
                "#955 closes #950 claim=unknown author=@AltewamaPrime CONFLICT",
                "#970 closes #42 claim=@same-user author=@same-user OK",
                "#971 closes #77 claim=unclaimed author=@someone OK",
            ],
        )
        self.assertEqual(
            [row.failed for row in rows],
            [True, True, True, False, False],
        )

    def test_allow_marks_the_conflict_but_does_not_fail(self):
        rows = self.rows([PR_955], allowed=(955,))
        self.assertEqual(
            [row.text for row in rows],
            [
                "#955 closes #950 claim=unknown author=@AltewamaPrime CONFLICT allowed",
            ],
        )
        self.assertFalse(rows[0].failed)


class CliTests(unittest.TestCase):
    def client(self, pulls=ALL_PULLS, issues=ALL_ISSUES, missing=()):
        return FakeClient(pulls, issues, missing)

    def test_check_exits_one_on_conflict_or_no_close(self):
        code, lines = run_main(["--check"], self.client())
        self.assertEqual(code, 1)
        self.assertEqual(
            lines,
            [
                "#935 NO-CLOSE author=@AltewamaPrime",
                "#936 closes #909 claim=@ashishdhillon author=@AltewamaPrime CONFLICT",
                "#955 closes #950 claim=unknown author=@AltewamaPrime CONFLICT",
                "#970 closes #42 claim=@same-user author=@same-user OK",
                "#971 closes #77 claim=unclaimed author=@someone OK",
            ],
        )

    def test_check_exits_zero_when_allow_covers_the_failure(self):
        code, lines = run_main(
            ["--check", "--allow", "955"],
            self.client([PR_955], {950: ISSUE_950}),
        )
        self.assertEqual(code, 0)
        self.assertEqual(
            lines,
            [
                "#955 closes #950 claim=unknown author=@AltewamaPrime CONFLICT allowed",
            ],
        )

    def test_check_reports_missing_issue_and_keeps_other_rows(self):
        code, lines = run_main(["--check"], self.client(missing={950}))
        self.assertEqual(code, 1)
        self.assertEqual(
            lines,
            [
                "#935 NO-CLOSE author=@AltewamaPrime",
                "#936 closes #909 claim=@ashishdhillon author=@AltewamaPrime CONFLICT",
                "#955 closes #950 claim=missing author=@AltewamaPrime CONFLICT",
                "#970 closes #42 claim=@same-user author=@same-user OK",
                "#971 closes #77 claim=unclaimed author=@someone OK",
            ],
        )

    def test_allow_marks_a_missing_issue_and_does_not_fail(self):
        code, lines = run_main(
            ["--check", "--allow", "955"],
            self.client([PR_955], missing={950}),
        )
        self.assertEqual(code, 0)
        self.assertEqual(
            lines,
            [
                "#955 closes #950 claim=missing author=@AltewamaPrime "
                "CONFLICT allowed",
            ],
        )

    def test_non_404_failure_still_aborts_the_audit(self):
        fake = self.client()

        def fail(number):
            raise SystemExit(
                f"error: gh api repos/{REPO}/issues/{number} failed "
                "(exit 1): gh: Server Error (HTTP 500)"
            )

        fake.issue = fail
        with self.assertRaises(SystemExit) as caught:
            run_main(["--check"], fake)
        self.assertNotIsInstance(caught.exception, _mod.NotFound)

    def test_not_found_from_pull_endpoint_still_aborts(self):
        fake = self.client()

        def fail(number):
            raise _mod.NotFound(
                f"error: gh api repos/{REPO}/pulls/{number} failed "
                "(exit 1): gh: Not Found (HTTP 404)"
            )

        fake.pull = fail
        with self.assertRaises(_mod.NotFound):
            run_main(["--pr", "936"], fake)
        self.assertEqual(fake.issue_calls, [])

    def test_not_found_from_open_pulls_endpoint_still_aborts(self):
        fake = self.client()

        def fail():
            raise _mod.NotFound(
                f"error: gh api repos/{REPO}/pulls?state=open failed "
                "(exit 1): gh: Not Found (HTTP 404)"
            )

        fake.open_pulls = fail
        with self.assertRaises(_mod.NotFound):
            run_main(["--check"], fake)
        self.assertEqual(fake.issue_calls, [])

    def test_pr_mode_prints_one_row_and_does_not_gate(self):
        fake = self.client()
        code, lines = run_main(["--pr", "936"], fake)
        self.assertEqual(code, 0)
        self.assertEqual(
            lines,
            [
                "#936 closes #909 claim=@ashishdhillon author=@AltewamaPrime CONFLICT",
            ],
        )
        self.assertEqual(fake.pull_calls, [936])
        self.assertEqual(fake.issue_calls, [909])

    def test_pr_mode_no_close(self):
        code, lines = run_main(["--pr", "935"], self.client())
        self.assertEqual(code, 0)
        self.assertEqual(lines, ["#935 NO-CLOSE author=@AltewamaPrime"])

    def test_pr_mode_reports_missing_issue_and_still_exits_zero(self):
        code, lines = run_main(["--pr", "955"], self.client(missing={950}))
        self.assertEqual(code, 0)
        self.assertEqual(
            lines,
            ["#955 closes #950 claim=missing author=@AltewamaPrime CONFLICT"],
        )


if __name__ == "__main__":
    unittest.main()
