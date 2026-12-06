#!/usr/bin/env python3
"""The one definition of a claimed issue, shared by the claim tools.

An issue is claimed when any of these is true:

* it carries the ``claim`` label (case-insensitive),
* its title starts with ``[claim]`` (case-insensitive, leading whitespace allowed),
* its assignee list is non-empty.

``tools/claim-conflicts.py`` imports the predicate, and ``tools/claims.ps1``
calls ``python tools/claim_state.py --classify`` with the ``gh issue list``
JSON on stdin, so the two tools cannot disagree about what a claim is (#996).
The label-repair workflow in ``claims.ps1`` still runs only for a ``[claim]``
title, never for an assignee-only claim.

    python tools/claim_state.py --classify < issues.json
"""

from __future__ import annotations

import argparse
import json
import re
import sys

CLAIM_LABEL = "claim"
CLAIM_TITLE = re.compile(r"^\s*\[claim\]", re.IGNORECASE)


def normalize_names(values) -> tuple[str, ...]:
    """Return non-empty label or assignee names from strings or API objects."""
    names = []
    for value in values or ():
        if isinstance(value, dict):
            value = value.get("name") or value.get("login") or ""
        name = str(value).strip().lstrip("@")
        if name:
            names.append(name)
    return tuple(names)


def title_is_claim(title: str) -> bool:
    """Return whether the title carries the ``[claim]`` prefix."""
    return bool(CLAIM_TITLE.match(title or ""))


def is_claimed(labels=(), title="", assignees=()) -> bool:
    """Return whether the issue carries any claim signal."""
    return (
        CLAIM_LABEL in {name.casefold() for name in normalize_names(labels)}
        or title_is_claim(title)
        or bool(normalize_names(assignees))
    )


def classify(payload: dict) -> dict:
    """Classify one gh issue payload for the shared CLI."""
    labels = normalize_names(payload.get("labels"))
    assignees = normalize_names(payload.get("assignees"))
    title = str(payload.get("title") or "")
    return {
        "number": int(payload["number"]),
        "claimed": is_claimed(labels, title, assignees),
        "title_claim": title_is_claim(title),
    }


def main(argv=None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--classify",
        action="store_true",
        required=True,
        help="read issue JSON on stdin and print [{number, claimed, title_claim}]",
    )
    parser.parse_args(argv)
    try:
        payloads = json.load(sys.stdin)
    except json.JSONDecodeError as error:
        sys.stderr.write(f"error: issue JSON on stdin is invalid: {error}\n")
        return 2
    if isinstance(payloads, dict):
        payloads = [payloads]
    if not isinstance(payloads, list):
        sys.stderr.write("error: issue JSON on stdin must be an array\n")
        return 2
    json.dump(
        [classify(payload) for payload in payloads],
        sys.stdout,
        separators=(",", ":"),
    )
    sys.stdout.write("\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
