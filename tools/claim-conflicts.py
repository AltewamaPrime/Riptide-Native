#!/usr/bin/env python3
"""Flag a pull request that closes an issue claimed by someone else.

A closing issue is claimed when it carries the `claim` label, its title starts
with `[claim]`, or it has an assignee. The claim owner is the first assignee,
falling back to the `Owner:` field in the issue body. A claimed issue with no
owner fails closed as `claim=unknown`.

    python tools/claim-conflicts.py --pr 936
    python tools/claim-conflicts.py --check
    python tools/claim-conflicts.py --check --allow 955

`--pr` prints one row per closing issue (or `NO-CLOSE`) and exits 0: it is a
report. `--check` audits the open PR set and exits 1 when any row is CONFLICT
or NO-CLOSE; `--allow <pr>` keeps the row visible but marks it allowed, for a
maintainer hand-off.

GitHub access is `gh api`, like the other tools. Parsing and the verdict are
pure functions so the self-test needs no network.
"""

from __future__ import annotations

import argparse
import json
import os
import re
import subprocess
import sys
from dataclasses import dataclass

DEFAULT_REPO = "Nixitov/Riptide-Native"

# GitHub's closing keywords, case-insensitive, optionally with a colon and
# either an explicit owner/repo qualifier or a full issue URL. The keyword and
# reference must stay on one line, as they do for GitHub's own parser.
CLOSING_RE = re.compile(
    r"(?i)\b(?:close[sd]?|fix(?:e[sd])?|resolve[sd]?)\b"
    r"[ \t]*:?[ \t]*"
    r"(?:"
    r"https://github\.com/(?P<url_repo>[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+)"
    r"/issues/(?P<url_number>[0-9]+)"
    r"|(?:(?P<repo>[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+))?#(?P<number>[0-9]+)"
    r")"
)
FENCE_OPEN_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
QUOTE_START_RE = re.compile(r"^ {0,3}>[ \t]?")
OWNER_RE = re.compile(r"(?im)^[ \t]*(?:[-*][ \t]+)?owner[ \t]*:[ \t]*(.+?)[ \t]*$")
LOGIN_RE = re.compile(r"^[A-Za-z0-9](?:[A-Za-z0-9-]{0,38})$")
UNASSIGNED = {"unassigned", "none", "nobody", "tbd", "n/a"}


class NotFound(SystemExit):
    """The GitHub API answered HTTP 404 for a requested resource.

    A SystemExit subclass keeps the existing fail-loud exit for a 404 outside
    the closing-issue lookup. Only that lookup treats it as a missing issue.
    """


@dataclass(frozen=True)
class ClosingRef:
    number: int
    repo: str | None = None


@dataclass(frozen=True)
class Pull:
    number: int
    author: str
    body: str = ""


@dataclass(frozen=True)
class Issue:
    number: int
    title: str = ""
    body: str = ""
    labels: tuple[str, ...] = ()
    assignees: tuple[str, ...] = ()


@dataclass(frozen=True)
class Row:
    text: str
    failed: bool


def _names(values) -> tuple[str, ...]:
    names = []
    for value in values or ():
        if isinstance(value, dict):
            value = value.get("name") or value.get("login") or ""
        value = str(value).strip().lstrip("@")
        if value:
            names.append(value)
    return tuple(names)


def pull_from_payload(payload: dict) -> Pull:
    user = payload.get("user") or {}
    author = user.get("login", "") if isinstance(user, dict) else str(user)
    return Pull(
        number=int(payload["number"]),
        author=str(author).strip().lstrip("@"),
        body=str(payload.get("body") or ""),
    )


def issue_from_payload(payload: dict) -> Issue:
    return Issue(
        number=int(payload["number"]),
        title=str(payload.get("title") or ""),
        body=str(payload.get("body") or ""),
        labels=_names(payload.get("labels")),
        assignees=_names(payload.get("assignees")),
    )


def _split_blockquote(line: str) -> tuple[int, str]:
    """Return the blockquote depth and the content after its markers."""
    depth = 0
    rest = line
    while True:
        match = QUOTE_START_RE.match(rest)
        if not match:
            return depth, rest
        rest = rest[match.end() :]
        depth += 1


def _strip_fenced_code(body: str) -> str:
    """Remove fenced code blocks, up to the end for an unterminated fence."""
    kept = []
    fence = None
    for line in (body or "").splitlines(keepends=True):
        probe = line.rstrip("\r\n")
        depth, content = _split_blockquote(probe)
        if fence is not None:
            marker, length, fence_depth = fence
            if depth < fence_depth:
                # The blockquote that held the fence ended; process the line.
                fence = None
            elif depth == fence_depth and re.fullmatch(
                r" {0,3}" + re.escape(marker) + "{%d,}[ \t]*" % length, content
            ):
                fence = None
                continue
            else:
                continue
        match = FENCE_OPEN_RE.fullmatch(content)
        if not match:
            kept.append(line)
            continue
        marker, info = match.groups()
        # A backtick fence cannot carry a backtick in its info string.
        if marker[0] == "`" and "`" in info:
            kept.append(line)
            continue
        # A fence is a block boundary: keep a blank line so inline parsing
        # cannot pair text from before and after it.
        kept.append("\n")
        fence = (marker[0], len(marker), depth)
    return "".join(kept)


def _closing_ticks(text: str, index: int, size: int) -> int | None:
    """Return the start of the next backtick run exactly `size` long."""
    while index < len(text):
        if text[index] != "`":
            index += 1
            continue
        start = index
        while index < len(text) and text[index] == "`":
            index += 1
        if index - start == size:
            return start
    return None


def _strip_inline_spans(text: str) -> str:
    """Remove inline code spans from one paragraph, keeping line breaks."""
    pieces = []
    index = 0
    while index < len(text):
        if text[index] != "`":
            pieces.append(text[index])
            index += 1
            continue
        start = index
        while index < len(text) and text[index] == "`":
            index += 1
        size = index - start
        closing = _closing_ticks(text, index, size)
        if closing is None:
            pieces.append(text[start:index])
            continue
        removed = text[start : closing + size]
        pieces.append("\n" * removed.count("\n") or " ")
        index = closing + size
    return "".join(pieces)


def _strip_inline_code(text: str) -> str:
    """Remove inline code spans per paragraph, keeping blank lines.

    A code span cannot cross a blank line, so an unmatched backtick in one
    paragraph must not pair with a backtick in a later one.
    """
    pieces = []
    paragraph = []
    for line in text.splitlines(keepends=True):
        if line.strip(" \t\r\n"):
            paragraph.append(line)
            continue
        if paragraph:
            pieces.append(_strip_inline_spans("".join(paragraph)))
            paragraph.clear()
        pieces.append(line)
    if paragraph:
        pieces.append(_strip_inline_spans("".join(paragraph)))
    return "".join(pieces)


def parse_closing_references(body: str) -> tuple[ClosingRef, ...]:
    """Return every Closes/Fixes/Resolves reference, in body order."""
    body = _strip_inline_code(_strip_fenced_code(body))
    refs = []
    seen = set()
    for match in CLOSING_RE.finditer(body):
        repo = match.group("url_repo") or match.group("repo")
        number = int(match.group("url_number") or match.group("number"))
        key = (number, repo.casefold() if repo else None)
        if key in seen:
            continue
        seen.add(key)
        refs.append(ClosingRef(number=number, repo=repo))
    return tuple(refs)


def parse_closing_issues(body: str, repo: str | None = None) -> tuple[int, ...]:
    """Return local issue numbers, dropping other-repository references."""
    numbers = []
    seen = set()
    for ref in parse_closing_references(body):
        if ref.repo and repo and ref.repo.casefold() != repo.casefold():
            continue
        if ref.number in seen:
            continue
        seen.add(ref.number)
        numbers.append(ref.number)
    return tuple(numbers)


def owner_from_body(body: str) -> str | None:
    match = OWNER_RE.search(body or "")
    if not match:
        return None
    first = re.split(r"[\s,]+", match.group(1).strip(), maxsplit=1)[0]
    first = first.lstrip("@")
    if not first or first.casefold() in UNASSIGNED or not LOGIN_RE.fullmatch(first):
        return None
    return first


def issue_claim(issue: Issue) -> tuple[str, str | None]:
    """Return ("unclaimed", None) or ("claimed", owner-or-None)."""
    labels = {label.casefold() for label in issue.labels}
    claimed = (
        "claim" in labels
        or issue.title.strip().casefold().startswith("[claim]")
        or bool(issue.assignees)
    )
    if not claimed:
        return ("unclaimed", None)
    if issue.assignees:
        return ("claimed", issue.assignees[0])
    return ("claimed", owner_from_body(issue.body))


def _issue_row(pull: Pull, issue: Issue, allowed: bool) -> Row:
    state, owner = issue_claim(issue)
    if state == "unclaimed":
        claim = "unclaimed"
        failed = False
    elif owner is None:
        claim = "unknown"
        failed = True
    else:
        claim = f"@{owner}"
        failed = owner.casefold() != pull.author.casefold()
    verdict = "CONFLICT" if failed else "OK"
    text = (
        f"#{pull.number} closes #{issue.number} claim={claim} "
        f"author=@{pull.author} {verdict}"
    )
    if allowed:
        text += " allowed"
        failed = False
    return Row(text=text, failed=failed)


def _no_close_row(pull: Pull, allowed: bool) -> Row:
    text = f"#{pull.number} NO-CLOSE author=@{pull.author}"
    if allowed:
        text += " allowed"
    return Row(text=text, failed=not allowed)


def _missing_issue_row(pull: Pull, number: int, allowed: bool) -> Row:
    text = (
        f"#{pull.number} closes #{number} claim=missing "
        f"author=@{pull.author} CONFLICT"
    )
    if allowed:
        text += " allowed"
    return Row(text=text, failed=not allowed)


def evaluate(
    pulls, issues, allowed=frozenset(), repo: str | None = None
) -> tuple[Row, ...]:
    """Build the rows for the given PR payloads and issue payloads."""
    rows = []
    ordered = sorted(
        pulls,
        key=lambda pull: int(
            pull.get("number") if isinstance(pull, dict) else pull.number
        ),
    )
    for payload in ordered:
        pull = pull_from_payload(payload) if isinstance(payload, dict) else payload
        refs = parse_closing_issues(pull.body, repo)
        if not refs:
            rows.append(_no_close_row(pull, pull.number in allowed))
            continue
        for number in refs:
            issue_payload = issues.get(number)
            if issue_payload is None:
                # A missing issue cannot be checked; fail closed instead of
                # treating it as unclaimed.
                rows.append(_missing_issue_row(pull, number, pull.number in allowed))
                continue
            issue = (
                issue_from_payload(issue_payload)
                if isinstance(issue_payload, dict)
                else issue_payload
            )
            rows.append(_issue_row(pull, issue, pull.number in allowed))
    return tuple(rows)


def decode_json(text: str, paginate: bool = False):
    """Decode one JSON value, or the concatenated pages `gh --paginate` emits."""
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


class GitHub:
    """The small `gh api` surface this tool needs."""

    def __init__(self, repo: str):
        self.repo = repo

    def pull(self, number: int) -> dict:
        return self._api(f"repos/{self.repo}/pulls/{number}")

    def issue(self, number: int) -> dict:
        return self._api(f"repos/{self.repo}/issues/{number}")

    def open_pulls(self) -> list[dict]:
        value = self._api(
            f"repos/{self.repo}/pulls?state=open&per_page=100", paginate=True
        )
        return value if isinstance(value, list) else []

    def _api(self, path: str, paginate: bool = False):
        command = ["gh", "api"]
        if paginate:
            command.append("--paginate")
        command.append(path)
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
            message = (
                f"error: gh api {path} failed (exit {completed.returncode}): {detail}"
            )
            if re.search(r"\bHTTP 404\b", detail):
                raise NotFound(message)
            raise SystemExit(message)
        return decode_json(completed.stdout, paginate=paginate)


def fetch_issues(github, numbers) -> dict[int, dict | None]:
    """Fetch each closing issue, keeping a 404 as an empty slot.

    `evaluate` turns an absent payload into the claim=missing row, so one
    deleted or transferred issue does not abort the rest of the audit. Any
    failure other than a 404 propagates.
    """
    issues = {}
    for number in numbers:
        try:
            issues[number] = github.issue(number)
        except NotFound:
            issues[number] = None
    return issues


def positive(text: str) -> int:
    try:
        number = int(text)
    except ValueError:
        raise argparse.ArgumentTypeError(f"{text!r} is not an integer")
    if number <= 0:
        raise argparse.ArgumentTypeError(f"{text!r} must be a positive integer")
    return number


def main(argv=None, *, client=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    selection = parser.add_mutually_exclusive_group(required=True)
    selection.add_argument("--pr", type=positive, metavar="N", help="report one PR")
    selection.add_argument(
        "--check",
        action="store_true",
        help="audit the open PR set and exit 1 on a failure",
    )
    parser.add_argument(
        "--allow",
        action="append",
        type=positive,
        default=[],
        metavar="N",
        help="keep a PR's row visible but do not fail on it (repeatable)",
    )
    parser.add_argument(
        "--repo",
        default=os.environ.get("GITHUB_REPOSITORY", DEFAULT_REPO),
        help=f"owner/repository (default: GITHUB_REPOSITORY or {DEFAULT_REPO})",
    )
    args = parser.parse_args(argv)
    allowed = frozenset(args.allow)
    github = client if client is not None else GitHub(args.repo)

    if args.pr is not None:
        payload = github.pull(args.pr)
        pull = pull_from_payload(payload)
        refs = parse_closing_issues(pull.body, args.repo)
        issues = fetch_issues(github, refs)
        rows = evaluate([payload], issues, allowed, args.repo)
    else:
        pulls = github.open_pulls()
        parsed = [pull_from_payload(payload) for payload in pulls]
        numbers = sorted(
            {
                number
                for pull in parsed
                for number in parse_closing_issues(pull.body, args.repo)
            }
        )
        issues = fetch_issues(github, numbers)
        rows = evaluate(pulls, issues, allowed, args.repo)

    for row in rows:
        print(row.text)
    if args.pr is not None:
        return 0
    return 1 if any(row.failed for row in rows) else 0


if __name__ == "__main__":
    sys.exit(main())
