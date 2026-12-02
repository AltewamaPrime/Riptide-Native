#!/usr/bin/env python3
"""Validate the visual-regression list and print a stable summary (Python 3 stdlib only).

Usage:
    python3 tools/visual-regressions.py [--list PATH] [--captures ROOT]

Checks performed:
    - Every required field (id, title, owner, status, expected, actual) is present.
    - owner is non-empty.
    - status is one of: open, fixed, wontfix.
    - No two regressions share the same id.
    - expected and actual are not absolute paths and do not contain "..".
    - With --captures: every expected and actual file exists under ROOT.

On success: print a count-by-status and count-by-owner summary, exit 0.
On error:   print all named errors to stderr, exit 1.
"""

import argparse
import os
import sys
import tomllib


VALID_STATUSES = {"open", "fixed", "wontfix"}
DEFAULT_LIST = os.path.join(
    os.path.dirname(__file__), "..", "docs", "visual-regressions.toml"
)


def _check_path(path, field, entry_id):
    """Return an error string if path is absolute or escapes root with '..'."""
    if os.path.isabs(path):
        return f"[{entry_id}] {field}: absolute path not allowed: {path!r}"
    parts = path.replace("\\", "/").split("/")
    if ".." in parts:
        return f"[{entry_id}] {field}: '..' not allowed in path: {path!r}"
    return None


def validate(regressions, captures_root=None):
    """Validate a list of regression dicts.

    Returns a list of error strings.  An empty list means all checks passed.
    Non-string fields are named errors; later checks never assume a type.
    """
    errors = []
    seen_ids = {}

    for idx, entry in enumerate(regressions):
        if not isinstance(entry, dict):
            errors.append(f"[entry #{idx + 1}] expected a table, got {type(entry).__name__}")
            continue

        raw_id = entry.get("id")
        label = repr(raw_id) if raw_id is not None else f"entry #{idx + 1}"

        strings = {}
        for field in ("id", "title", "owner", "status", "expected", "actual"):
            if field not in entry:
                errors.append(f"[{label}] missing required field: {field!r}")
                continue
            value = entry[field]
            if isinstance(value, str):
                strings[field] = value
            else:
                errors.append(
                    f"[{label}] {field}: expected a string, got {type(value).__name__}"
                )

        validated_id = strings.get("id")
        if validated_id is not None and not validated_id.strip():
            errors.append(f"[{label}] id: must not be empty")
        if validated_id is not None and validated_id.strip():
            if validated_id in seen_ids:
                errors.append(
                    f"[{label}] duplicate id; first seen at entry #{seen_ids[validated_id] + 1}"
                )
            else:
                seen_ids[validated_id] = idx

        title = strings.get("title")
        if title is not None and not title.strip():
            errors.append(f"[{label}] title: must not be empty")

        owner = strings.get("owner")
        if owner is not None and not owner.strip():
            errors.append(f"[{label}] owner is empty")

        status = strings.get("status")
        if status is not None and status not in VALID_STATUSES:
            errors.append(
                f"[{label}] unknown status {status!r}; "
                f"expected one of: {', '.join(sorted(VALID_STATUSES))}"
            )

        unsafe_fields = set()
        for field in ("expected", "actual"):
            path = strings.get(field)
            if path is None:
                continue
            if not path.strip():
                errors.append(f"[{label}] {field}: must not be empty")
                unsafe_fields.add(field)
                continue
            err = _check_path(path, field, label)
            if err:
                errors.append(err)
                unsafe_fields.add(field)

        if captures_root is not None:
            for field in ("expected", "actual"):
                path = strings.get(field)
                if path is not None and field not in unsafe_fields:
                    full = os.path.join(captures_root, path)
                    if not os.path.exists(full):
                        errors.append(
                            f"[{label}] {field}: file not found under captures root: {path!r}"
                        )

    return errors


def summarise(regressions):
    """Return a stable summary string: count by status, then by owner."""
    status_counts = {}
    owner_counts = {}
    for entry in regressions:
        status = entry.get("status", "unknown")
        owner = entry.get("owner", "(unknown)")
        status_counts[status] = status_counts.get(status, 0) + 1
        owner_counts[owner] = owner_counts.get(owner, 0) + 1

    lines = [f"regressions: {len(regressions)}"]
    lines.append("")
    lines.append("by status:")
    for key in sorted(status_counts):
        lines.append(f"  {key}: {status_counts[key]}")
    lines.append("")
    lines.append("by owner:")
    for key in sorted(owner_counts):
        lines.append(f"  {key}: {owner_counts[key]}")
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--list",
        metavar="PATH",
        default=DEFAULT_LIST,
        help="path to the TOML regression list (default: docs/visual-regressions.toml)",
    )
    parser.add_argument(
        "--captures",
        metavar="ROOT",
        default=None,
        help="capture root directory; when given, image paths are checked for existence",
    )
    args = parser.parse_args()

    try:
        with open(args.list, "rb") as fh:
            data = tomllib.load(fh)
    except OSError as exc:
        parser.exit(1, f"cannot open list: {exc}\n")
    except tomllib.TOMLDecodeError as exc:
        parser.exit(1, f"TOML parse error in {args.list!r}: {exc}\n")

    regressions = data.get("regression", [])
    if not isinstance(regressions, list):
        parser.exit(1, "expected [[regression]] tables at the top level\n")

    errors = validate(regressions, captures_root=args.captures)
    if errors:
        for err in errors:
            print(err, file=sys.stderr)
        sys.exit(1)

    print(summarise(regressions))


if __name__ == "__main__":
    main()
