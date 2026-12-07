#!/usr/bin/env python3
"""Generate the available-work board from the open issues.

The board is a view, not a source of truth: every row comes from an open
issue's labels, title and assignees. An issue is classified in this order:

    claimed    the `claim` label, a `[claim]` title, or an assignee
    blocked    the `blocked` label
    needs-live the `needs-live` label
    available  the `available` label
    other      none of the above

Claimed wins over `available` when an assignee exists, and a `[claim]` title
without the label is still claimed. An offline row's size comes from the
issue body's `Size:` field; a missing size prints `?` rather than guessing.

    python tools/work-board.py --check
    python tools/work-board.py --check --input issues.json
    python tools/work-board.py --write --dry-run
    python tools/work-board.py --write
    python tools/work-board.py --check --repo some/fork

`--check` prints the five counts and one row per open issue. `--write` renders
the body for #586 and updates it with `gh issue edit --body-file`; `--dry-run`
prints that body without touching the issue. `--input` reads issue JSON from a
file (or `-` for stdin), which is the offline test path. Without `--input`, the
open issues are read with `gh api --paginate`; that live path needs an
authenticated `gh` and is the only part these tests cannot exercise.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path

from claim_state import is_claimed, normalize_names
from cli_utf8 import configure_utf8_stdio

DEFAULT_REPO = "Nixitov/Riptide-Native"
DEFAULT_BOARD = 586
CLASSES = ("available", "claimed", "needs-live", "blocked", "other")
SIZE_RE = re.compile(
    r"(?im)^[ \t]*size[ \t]*:[ \t]*([A-Za-z0-9?]+)[ \t]*\r?$"
)

# The preamble, live heading and footer are the #586 prose copied on
# 2026-12-07 so --write does not silently rewrite the board's voice. Only the
# counts and rows are generated. The stale "native lane holds #483/#499"
# sentence was dropped because #500 has landed.
PREAMBLE = (
    "Open, unowned items. Claim per `docs/agent-process.md`: open a "
    "`[claim] <short title>` issue, add the `claim` label, and wait for the "
    "acknowledgement before starting. Every item carries scope, acceptance, a "
    "stop condition and the evidence that grounds it."
)
LIVE_HEADING = (
    "## Live: requires running the title (claim only if you have your own copy)"
)
FOOTER = (
    "Filter by `available`; live items also carry `needs-live`. They are open "
    "to any contributor who has their own copy of the title: build it locally, "
    "keep the evidence to logs, counters and hashes, and never commit game "
    "data. The one-instance limit applies to the maintainer machine; claim the "
    "issue first so two people do not run the same capture. This index is "
    "regenerated from open issues; if a number is missing here, filter the "
    "label instead."
)


@dataclass(frozen=True)
class Issue:
    number: int
    title: str = ""
    body: str = ""
    labels: tuple[str, ...] = ()
    assignees: tuple[str, ...] = ()

    @property
    def size(self) -> str:
        return size_from_body(self.body)


def size_from_body(body: str) -> str:
    """Return the uppercase `Size:` value from an issue body, or `?`."""
    match = SIZE_RE.search(body or "")
    if not match:
        return "?"
    return match.group(1).upper()


def issue_from_payload(payload: dict) -> Issue:
    """Build an Issue from one `gh` issue payload."""
    return Issue(
        number=int(payload["number"]),
        title=str(payload.get("title") or ""),
        body=str(payload.get("body") or ""),
        labels=normalize_names(payload.get("labels")),
        assignees=normalize_names(payload.get("assignees")),
    )


def issues_from_payloads(payloads) -> tuple[Issue, ...]:
    """Parse an issue list, dropping pull requests and accepting Issue values."""
    if isinstance(payloads, dict):
        payloads = payloads.get("issues", [payloads])
    issues = []
    for payload in payloads or ():
        if isinstance(payload, dict):
            if "pull_request" in payload:
                continue
            issues.append(issue_from_payload(payload))
        else:
            issues.append(payload)
    return tuple(issues)


def _as_issues(items) -> tuple[Issue, ...]:
    if isinstance(items, dict):
        return issues_from_payloads(items)
    items = tuple(items)
    if all(isinstance(item, Issue) for item in items):
        return items
    return issues_from_payloads(items)


def classify_issue(issue: Issue) -> str:
    """Return one of the five board classes for an issue."""
    labels = {name.casefold() for name in issue.labels}
    if is_claimed(issue.labels, issue.title, issue.assignees):
        return "claimed"
    if "blocked" in labels:
        return "blocked"
    if "needs-live" in labels:
        return "needs-live"
    if "available" in labels:
        return "available"
    return "other"


def group_issues(payloads) -> dict[str, tuple[Issue, ...]]:
    """Group parsed issues by class, each group sorted by issue number."""
    groups: dict[str, list[Issue]] = {name: [] for name in CLASSES}
    for issue in _as_issues(payloads):
        groups[classify_issue(issue)].append(issue)
    return {
        name: tuple(sorted(items, key=lambda item: item.number))
        for name, items in groups.items()
    }


def count_classes(payloads) -> dict[str, int]:
    """Return the five class counts."""
    groups = group_issues(payloads)
    return {name: len(groups[name]) for name in CLASSES}


def table_cell(text: str) -> str:
    """Make a value safe for one markdown table cell.

    Line breaks become spaces, and both backslashes and pipes are escaped so a
    title ending in ``\\|`` cannot close the cell early. Internal runs of spaces
    are left alone; the cell is still one line.
    """
    value = str(text).replace("\r\n", "\n").replace("\r", "\n")
    value = value.replace("\n", " ")
    return value.replace("\\", "\\\\").replace("|", "\\|")


def _bullets(issues) -> list[str]:
    if not issues:
        return ["_None._"]
    return [f"- #{issue.number} {issue.title}" for issue in issues]


def render_check(payloads) -> str:
    """Render the `--check` report: counts first, then one row per issue."""
    issues = _as_issues(payloads)
    counts = count_classes(issues)
    summary = " ".join(f"{name}={counts[name]}" for name in CLASSES)
    lines = [f"work-board: {len(issues)} open issue(s): {summary}"]
    groups = group_issues(issues)
    for name in CLASSES:
        for issue in groups[name]:
            lines.append(f"{name} #{issue.number} [{issue.size}] {issue.title}")
    return "\n".join(lines) + "\n"


def render_board(payloads) -> str:
    """Render the ready-to-publish #586 body."""
    issues = _as_issues(payloads)
    groups = group_issues(issues)
    offline = groups["available"]
    live = groups["needs-live"]
    lines = [
        "Program map (five streams): #1269",
        "",
        "# Available work",
        "",
        PREAMBLE,
        "",
        (
            f"Counts at last refresh: **{len(offline)} offline**, "
            f"**{len(live)} scheduled/live**, "
            f"**{len(groups['claimed'])} claimed**, "
            f"**{len(groups['blocked'])} blocked**."
        ),
        "",
        "## Offline",
        "",
        "| # | Size | Title |",
        "| --- | --- | --- |",
    ]
    if offline:
        lines.extend(
            f"| #{issue.number} | {issue.size} | {table_cell(issue.title)} |"
            for issue in offline
        )
    else:
        lines.append("| _None._ | | |")
    lines.extend(["", "## Claimed", ""])
    lines.extend(_bullets(groups["claimed"]))
    lines.extend(["", LIVE_HEADING, ""])
    lines.extend(_bullets(live))
    lines.extend(["", "## Blocked", ""])
    lines.extend(_bullets(groups["blocked"]))
    lines.extend(["", FOOTER])
    return "\n".join(lines) + "\n"


def decode_json(text: str, paginate: bool = False):
    """Decode one JSON value, or concatenated pages like `gh api --paginate`."""
    text = (text or "").strip()
    if not text:
        return [] if paginate else None
    decoder = json.JSONDecoder()
    values = []
    index = 0
    while index < len(text):
        while index < len(text) and text[index].isspace():
            index += 1
        if index >= len(text):
            break
        value, index = decoder.raw_decode(text, index)
        values.append(value)
    if not values:
        return [] if paginate else None
    if not paginate:
        return values[-1]
    flattened = []
    for value in values:
        if isinstance(value, list):
            flattened.extend(value)
        else:
            flattened.append(value)
    return flattened


def edit_command(repo: str, number: int, path: str) -> list[str]:
    """The live edit command, kept pure so the self-test can name it."""
    return [
        "gh",
        "issue",
        "edit",
        str(number),
        "--repo",
        repo,
        "--body-file",
        path,
    ]


def read_input(path: str) -> str:
    """Read issue JSON from a file, or stdin for `-`."""
    if not path:
        raise SystemExit("error: --input must not be empty")
    if path == "-":
        if hasattr(sys.stdin, "reconfigure"):
            sys.stdin.reconfigure(encoding="utf-8", errors="replace")
        return sys.stdin.read()
    try:
        return Path(path).read_text(encoding="utf-8")
    except OSError as error:
        raise SystemExit(f"error: cannot read {path}: {error}")


class GitHub:
    """The small `gh` surface this tool needs."""

    def __init__(self, repo: str):
        self.repo = repo

    def open_issues(self) -> tuple[Issue, ...]:
        path = f"repos/{self.repo}/issues?state=open&per_page=100"
        output = self._run(
            ["gh", "api", "--paginate", path],
            f"gh api {path}",
        )
        return issues_from_payloads(decode_json(output, paginate=True))

    def edit_issue(self, number: int, body: str) -> None:
        path = None
        try:
            with tempfile.NamedTemporaryFile(
                "w",
                encoding="utf-8",
                newline="\n",
                suffix=".md",
                delete=False,
            ) as handle:
                handle.write(body)
                path = handle.name
            self._run(
                edit_command(self.repo, number, path),
                f"gh issue edit {number}",
            )
        finally:
            if path:
                try:
                    os.unlink(path)
                except OSError:
                    pass

    @staticmethod
    def _run(command: list[str], what: str) -> str:
        try:
            completed = subprocess.run(
                command,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                check=False,
            )
        except OSError as error:
            raise SystemExit(f"error: cannot run gh: {error}")
        if completed.returncode != 0:
            detail = (completed.stderr or completed.stdout or "").strip()
            raise SystemExit(
                f"error: {what} failed (exit {completed.returncode}): {detail}"
            )
        return completed.stdout


def positive(text: str) -> int:
    try:
        number = int(text)
    except ValueError:
        raise argparse.ArgumentTypeError(f"{text!r} is not an integer")
    if number <= 0:
        raise argparse.ArgumentTypeError(f"{text!r} must be a positive integer")
    return number


def main(argv=None, *, client=None) -> int:
    configure_utf8_stdio(newline="\n")
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    action = parser.add_mutually_exclusive_group(required=True)
    action.add_argument(
        "--check",
        action="store_true",
        help="print the classification counts and one row per open issue",
    )
    action.add_argument(
        "--write",
        action="store_true",
        help="render the board body and update the board issue",
    )
    parser.add_argument(
        "--dry-run",
        action="store_true",
        help="with --write, print the body and do not edit the issue",
    )
    parser.add_argument(
        "--input",
        metavar="FILE",
        help="read issue JSON from FILE instead of gh; '-' reads stdin",
    )
    parser.add_argument(
        "--repo",
        default=os.environ.get("GITHUB_REPOSITORY", DEFAULT_REPO),
        help=f"owner/repository (default: GITHUB_REPOSITORY or {DEFAULT_REPO})",
    )
    parser.add_argument(
        "--issue",
        type=positive,
        default=DEFAULT_BOARD,
        metavar="N",
        help=f"board issue number for --write (default: {DEFAULT_BOARD})",
    )
    args = parser.parse_args(argv)
    if args.dry_run and not args.write:
        parser.error("--dry-run requires --write")
    if args.write and args.input is not None and not args.dry_run:
        parser.error("--write with --input requires --dry-run")

    if args.input is not None:
        payloads = issues_from_payloads(
            decode_json(read_input(args.input), paginate=True)
        )
    else:
        github = client if client is not None else GitHub(args.repo)
        payloads = github.open_issues()

    if args.check:
        sys.stdout.write(render_check(payloads))
        return 0

    body = render_board(payloads)
    if args.dry_run:
        sys.stdout.write(body)
        return 0

    github = client if client is not None else GitHub(args.repo)
    github.edit_issue(args.issue, body)
    print(
        f"work-board: updated #{args.issue} in {args.repo} "
        f"from {len(payloads)} open issue(s)"
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
