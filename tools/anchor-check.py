#!/usr/bin/env python3
"""Check that a Markdown ``#anchor`` link names a heading.

Usage:
    python tools/anchor-check.py
    python tools/anchor-check.py --report
    python tools/anchor-check.py --path docs/glossary.md
    python tools/anchor-check.py --allowlist docs/anchor-allowlist.txt

The default targets are every ``*.md`` file under ``docs/``. For each file the
checker collects the heading anchors GitHub would generate (lowercase, spaces
to ``-``, punctuation dropped except ``-`` and ``_``, emphasis markers removed,
duplicate headings get ``-1``, ``-2`` ...) and requires every ``[text](#anchor)``
link in that file to name one of them. A relative
``[text](other.md#anchor)`` link whose target
resolves anywhere inside the repository is checked the same way, whether the
target is under ``docs/`` or a root file such as ``../CONTRIBUTING.md``: the
target's headings are built from its own text and the fragment must name one of
them. External URLs (``https:``, ``mailto:``), absolute site links (``/...``),
links to files outside the repository (including ``..`` paths that escape the
tree), and non-Markdown targets stay out of scope and are counted as skipped,
not failed.

A same-file problem is reported as ``file:line anchor=#x -> no heading``. A
cross-file problem is reported as ``file:line -> target.md#anchor -> no heading``
or ``-> no such file``. The allowlist holds one problem per line, written
exactly as the row's prefix: ``file:line anchor=#x`` for a same-file problem or
``file:line -> target.md#x`` for a cross-file problem. A listed problem is
suppressed; a listed entry that no longer matches a problem is stale and fails.
With ``--path``, only entries whose source is one of the checked files are
applied and stale-checked.

ATX headings and single-line setext headings are collected. A destination may
be wrapped in ``<...>`` or contain balanced parentheses, and may be followed by
a quoted or parenthesized title. Headings and links inside fenced code blocks,
and links inside same-line inline code spans, are ignored. Reference-style
links, HTML anchors and HTML comments are out of scope.

``--report`` prints per-file counts and exits 0 even when anchors are broken.
The normal mode exits 0 when every checked anchor resolves, 1 when at least one
fails or a listed entry is stale, and 2 when the targets or the allowlist are
invalid.
"""

from __future__ import annotations

import argparse
from dataclasses import dataclass
import html
from pathlib import Path
import re
import string
import sys
from urllib.parse import unquote

DOCS_RELATIVE = "docs"

ATX_HEADING_RE = re.compile(r"^ {0,3}(#{1,6})(?:[ \t]+(.*?))?[ \t]*$")
SETEXT_UNDERLINE_RE = re.compile(r"^ {0,3}(?:=+|-+)[ \t]*$")
CLOSING_HASHES_RE = re.compile(r"[ \t]+#+[ \t]*$")
FENCE_OPEN_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})(.*)$")
FENCE_CLOSE_RE = re.compile(r"^ {0,3}(`{3,}|~{3,})[ \t]*$")
EMPHASIS_UNDERSCORE_RE = re.compile(r"(?<!\w)_+(?=\S)(.+?)(?<=\S)_+(?!\w)")
ESCAPED_UNDERSCORE_RE = re.compile(r"(?<!\\)((?:\\\\)*)\\_")
INLINE_CODE_RE = re.compile(r"(`+)(.+?)\1")
IMAGE_RE = re.compile(r"!\[([^\]]*)\]\([^)]*\)")
LINK_TEXT_RE = re.compile(r"\[([^\]]*)\]\([^)]*\)")
REFERENCE_LINK_RE = re.compile(r"\[([^\]]*)\]\[[^\]]*\]")
HTML_TAG_RE = re.compile(r"<[^>]*>")
ALLOWLIST_ANCHOR_RE = re.compile(r"#[^\s]+")
SCHEME_RE = re.compile(r"^[A-Za-z][A-Za-z0-9+.-]*:")

STALE_ERROR = "ANCHOR_CHECK_STALE_ALLOWLIST"
ALLOWLIST_ERROR = "ANCHOR_CHECK_ALLOWLIST"
INPUT_ERROR = "ANCHOR_CHECK_INPUT"
ROOT_ERROR = "ANCHOR_CHECK_ROOT"


class AllowlistError(Exception):
    """The allowlist file is missing, malformed, or unreadable."""


@dataclass(frozen=True)
class Problem:
    source: str
    line: int
    anchor: str
    target: str | None = None
    reason: str = "no heading"

    @property
    def key(self) -> str:
        if self.target is not None:
            return f"{self.source}:{self.line} -> {self.target}{self.anchor}"
        return f"{self.source}:{self.line} anchor={self.anchor}"

    def __str__(self) -> str:
        if self.target is not None:
            return f"{self.key} -> {self.reason}"
        return f"{self.key} -> no heading"


@dataclass(frozen=True)
class FileResult:
    source: str
    checked: int
    skipped: int
    problems: tuple[Problem, ...]


def _within(path: Path, root: Path) -> bool:
    try:
        path.relative_to(root)
    except ValueError:
        return False
    return True


def _display(path: Path, root: Path) -> str:
    if _within(path, root):
        return path.relative_to(root).as_posix()
    return path.as_posix()


def _heading_text(raw: str) -> str:
    """Return the visible text of a heading before it is slugged."""
    protected: list[str] = []

    def protect(value: str) -> str:
        protected.append(value)
        return f"\x00{len(protected) - 1}\x00"

    def protect_escape(match: re.Match[str]) -> str:
        return match.group(1) + protect("_")

    text = INLINE_CODE_RE.sub(lambda match: protect(match.group(2)), raw)
    text = ESCAPED_UNDERSCORE_RE.sub(protect_escape, text)
    text = CLOSING_HASHES_RE.sub("", text)
    text = IMAGE_RE.sub(r"\1", text)
    text = LINK_TEXT_RE.sub(r"\1", text)
    text = REFERENCE_LINK_RE.sub(r"\1", text)
    text = HTML_TAG_RE.sub("", text)
    text = text.replace("`", "").replace("*", "").replace("~~", "")
    text = EMPHASIS_UNDERSCORE_RE.sub(r"\1", text)
    for index, value in enumerate(protected):
        text = text.replace(f"\x00{index}\x00", value)
    return html.unescape(text)


def _slug(text: str) -> str:
    """Build one GitHub-style anchor from heading text."""
    text = text.lower()
    text = re.sub(r"[^\w\s-]", "", text, flags=re.UNICODE)
    return text.strip().replace(" ", "-")


def _fence_mask(lines: list[str]) -> list[bool]:
    """Mark the lines that belong to a fenced code block, fences included."""
    mask = [False] * len(lines)
    fence: str | None = None
    for number, line in enumerate(lines):
        if fence is not None:
            mask[number] = True
            closing = FENCE_CLOSE_RE.match(line)
            if (
                closing is not None
                and closing.group(1)[0] == fence[0]
                and len(closing.group(1)) >= len(fence)
            ):
                fence = None
            continue
        opening = FENCE_OPEN_RE.match(line)
        if opening is None:
            continue
        marker = opening.group(1)
        if marker[0] == "`" and "`" in opening.group(2):
            continue
        mask[number] = True
        fence = marker
    return mask


def heading_anchors(lines: list[str]) -> set[str]:
    """Return the anchors GitHub would generate for the headings in a file."""
    anchors: set[str] = set()
    occurrences: dict[str, int] = {}
    fenced = _fence_mask(lines)

    def add(raw: str) -> None:
        base = _slug(_heading_text(raw))
        if not base:
            return
        result = base
        while result in occurrences:
            occurrences[base] += 1
            result = f"{base}-{occurrences[base]}"
        occurrences[result] = 0
        anchors.add(result)

    number = 0
    while number < len(lines):
        line = lines[number]
        if fenced[number]:
            number += 1
            continue

        heading = ATX_HEADING_RE.match(line)
        if heading is not None:
            add(heading.group(2) or "")
            number += 1
            continue

        if (
            line.strip()
            and number + 1 < len(lines)
            and not fenced[number + 1]
            and SETEXT_UNDERLINE_RE.match(lines[number + 1])
        ):
            add(line.strip())
            number += 2
            continue

        number += 1
    return anchors


def _escaped(line: str, offset: int) -> bool:
    backslashes = 0
    number = offset - 1
    while number >= 0 and line[number] == "\\":
        backslashes += 1
        number -= 1
    return backslashes % 2 == 1


def _inline_code_ranges(line: str) -> list[tuple[int, int]]:
    return [(match.start(), match.end()) for match in INLINE_CODE_RE.finditer(line)]


def _inside(offset: int, ranges: list[tuple[int, int]]) -> bool:
    return any(start <= offset < end for start, end in ranges)


def _ascii_escaped(text: str, index: int) -> bool:
    """True when ``text[index]`` starts a CommonMark backslash escape."""
    return (
        text[index] == "\\"
        and index + 1 < len(text)
        and text[index + 1] in string.punctuation
    )


def _unescape_destination(text: str) -> str:
    result: list[str] = []
    index = 0
    while index < len(text):
        if _ascii_escaped(text, index):
            result.append(text[index + 1])
            index += 2
        else:
            result.append(text[index])
            index += 1
    return "".join(result)


def _link_destination(line: str, index: int) -> tuple[str, int] | None:
    """Parse a link destination and optional title after ``(``.

    Returns the raw destination and the offset just past the closing ``)``.
    Bare destinations may contain balanced parentheses; angle destinations may
    contain spaces. A title is accepted only after whitespace, as in GFM.
    """
    length = len(line)
    while index < length and line[index] in " \t":
        index += 1
    if index >= length:
        return None

    if line[index] == "<":
        start = index + 1
        index = start
        while index < length:
            if _ascii_escaped(line, index):
                index += 2
                continue
            if line[index] == ">":
                break
            index += 1
        if index >= length:
            return None
        target = line[start:index]
        index += 1
    else:
        start = index
        depth = 0
        while index < length:
            character = line[index]
            if _ascii_escaped(line, index):
                index += 2
                continue
            if character == "(":
                depth += 1
            elif character == ")":
                if depth == 0:
                    break
                depth -= 1
            elif character in " \t":
                break
            index += 1
        if index == start:
            return None
        target = line[start:index]

    spaced = False
    while index < length and line[index] in " \t":
        spaced = True
        index += 1
    if spaced and index < length and line[index] in "\"'(":
        closer = ")" if line[index] == "(" else line[index]
        index += 1
        while index < length:
            if _ascii_escaped(line, index):
                index += 2
                continue
            if line[index] == closer:
                index += 1
                break
            index += 1
        else:
            return None
        while index < length and line[index] in " \t":
            index += 1

    if index >= length or line[index] != ")":
        return None
    return _unescape_destination(target), index + 1


def _iter_links(line: str):
    """Yield ``(start, target)`` for each inline link on one line."""
    index = 0
    length = len(line)
    while index < length:
        start = line.find("[", index)
        if start < 0:
            return
        closing = line.find("]", start + 1)
        if closing < 0 or closing + 1 >= length or line[closing + 1] != "(":
            index = start + 1
            continue
        parsed = _link_destination(line, closing + 2)
        if parsed is None:
            index = start + 1
            continue
        target, end = parsed
        yield start, target
        index = end


def _has_fragment(target: str) -> bool:
    return "#" in target


def _cross_file_target(
    target: str,
    source_path: Path,
    root: Path,
    anchor_cache: dict[Path, set[str] | None],
) -> tuple[str, set[str] | None] | None:
    """Resolve an in-scope cross-file fragment to its display name and anchors.

    Returns ``None`` when the link is out of scope: no path, a scheme, an
    absolute site path, a target outside the repository, or a non-Markdown
    target. The anchors are ``None`` when the Markdown target does not exist.
    Results are cached per resolved path for the duration of one run.
    """
    path_part, separator, _fragment = target.partition("#")
    if not path_part or not separator:
        return None
    if path_part.startswith("/") or SCHEME_RE.match(path_part):
        return None

    resolved = (source_path.parent / unquote(path_part)).resolve()
    if not _within(resolved, root) or resolved.suffix.lower() != ".md":
        return None

    if resolved not in anchor_cache:
        if resolved.is_file():
            text = resolved.read_text(encoding="utf-8-sig", errors="replace")
            anchor_cache[resolved] = heading_anchors(text.splitlines())
        else:
            anchor_cache[resolved] = None
    return _display(resolved, root), anchor_cache[resolved]


def scan_text(
    text: str,
    source: str,
    *,
    path: Path | None = None,
    root: Path | None = None,
    anchor_cache: dict[Path, set[str] | None] | None = None,
) -> tuple[int, int, list[Problem]]:
    lines = text.splitlines()
    anchors = heading_anchors(lines)
    fenced = _fence_mask(lines)
    checked = 0
    skipped = 0
    problems: list[Problem] = []

    for number, line in enumerate(lines, 1):
        if fenced[number - 1]:
            continue
        code_ranges = _inline_code_ranges(line)
        for start, target in _iter_links(line):
            if start > 0 and line[start - 1] == "!":
                continue
            if _escaped(line, start) or _inside(start, code_ranges):
                continue
            if target.startswith("#"):
                raw_anchor = target[1:]
                if not raw_anchor:
                    continue
                checked += 1
                if unquote(raw_anchor) not in anchors:
                    problems.append(Problem(source, number, f"#{raw_anchor}"))
            elif _has_fragment(target):
                cross_file = None
                if (
                    path is not None
                    and root is not None
                    and anchor_cache is not None
                ):
                    cross_file = _cross_file_target(target, path, root, anchor_cache)
                if cross_file is None:
                    skipped += 1
                    continue
                target_display, target_anchors = cross_file
                raw_anchor = target.partition("#")[2]
                if not raw_anchor:
                    skipped += 1
                    continue
                checked += 1
                if target_anchors is None:
                    problems.append(
                        Problem(
                            source,
                            number,
                            f"#{raw_anchor}",
                            target_display,
                            "no such file",
                        )
                    )
                elif unquote(raw_anchor) not in target_anchors:
                    problems.append(
                        Problem(source, number, f"#{raw_anchor}", target_display)
                    )
    return checked, skipped, problems


def _default_targets(root: Path) -> list[Path] | None:
    docs = root / DOCS_RELATIVE
    if not docs.is_dir():
        return None
    targets = [
        path.resolve()
        for path in docs.rglob("*")
        if path.is_file() and path.suffix.lower() == ".md"
    ]
    return sorted(targets, key=lambda path: _display(path, root))


def _deduplicate(paths: list[Path]) -> list[Path]:
    seen: set[Path] = set()
    unique: list[Path] = []
    for path in paths:
        if path not in seen:
            seen.add(path)
            unique.append(path)
    return unique


def scan_file(
    path: Path, root: Path, anchor_cache: dict[Path, set[str] | None]
) -> FileResult:
    text = path.read_text(encoding="utf-8-sig", errors="replace")
    source = _display(path, root)
    checked, skipped, problems = scan_text(
        text, source, path=path, root=root, anchor_cache=anchor_cache
    )
    return FileResult(source, checked, skipped, tuple(problems))


def _normalize_entry(raw: str) -> str:
    entry = raw.strip().replace("\\", "/")
    while entry.startswith("./"):
        entry = entry[2:]
    return entry


def _allowlist_source(entry: str) -> str | None:
    if " -> " in entry:
        head, separator, target = entry.partition(" -> ")
        target_path, hashmark, anchor = target.rpartition("#")
        if (
            not separator
            or not target_path
            or not hashmark
            or ALLOWLIST_ANCHOR_RE.fullmatch(f"#{anchor}") is None
        ):
            return None
    else:
        head, separator, anchor = entry.partition(" anchor=")
        if not separator or ALLOWLIST_ANCHOR_RE.fullmatch(anchor) is None:
            return None
    source, separator, line = head.rpartition(":")
    if not separator or not source or not line.isdigit() or int(line) < 1:
        return None
    return source


def _read_allowlist(
    path: Path, root: Path, checked_sources: set[str], full_scope: bool
) -> set[str]:
    display = _display(path, root)
    if not path.is_file():
        raise AllowlistError(f"cannot read {display}: no such file")
    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeDecodeError) as exc:
        raise AllowlistError(f"cannot read {display}: {exc}") from exc

    entries: set[str] = set()
    for number, raw in enumerate(lines, 1):
        entry = _normalize_entry(raw)
        if not entry:
            continue
        source = _allowlist_source(entry)
        if source is None:
            raise AllowlistError(f"{display}:{number}: malformed entry: {raw.strip()}")
        if entry in entries:
            raise AllowlistError(f"{display}:{number}: duplicate entry: {entry}")
        if full_scope or source in checked_sources:
            entries.add(entry)
    return entries


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description=(
            "Check that Markdown #anchor links name a heading in the same file "
            "or in a Markdown target inside the repository."
        ),
    )
    parser.add_argument(
        "--path",
        action="append",
        metavar="FILE",
        help=(
            "Markdown file to check, relative to --root; repeat as needed. "
            "Default: every *.md file under docs/."
        ),
    )
    parser.add_argument(
        "--root",
        metavar="DIR",
        help="repository root for relative paths (default: current directory)",
    )
    parser.add_argument(
        "--allowlist",
        metavar="FILE",
        help=(
            "file of known problems, one 'file:line anchor=#x' (same-file) or "
            "'file:line -> target.md#x' (cross-file) per line; relative to --root"
        ),
    )
    parser.add_argument(
        "--report",
        action="store_true",
        help="print per-file counts and exit 0 even when an anchor is broken",
    )
    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)

    root = Path(args.root).resolve() if args.root else Path.cwd().resolve()
    if not root.is_dir():
        print(f"{ROOT_ERROR}: {root} is not a directory", file=sys.stderr)
        return 2

    if args.path:
        targets = []
        for raw in args.path:
            path = Path(raw)
            target = path if path.is_absolute() else root / path
            target = target.resolve()
            if not _within(target, root) or not target.is_file():
                print(f"{INPUT_ERROR}: no such Markdown file: {raw}", file=sys.stderr)
                return 2
            targets.append(target)
    else:
        discovered = _default_targets(root)
        if discovered is None:
            print(f"{INPUT_ERROR}: no such directory: {DOCS_RELATIVE}", file=sys.stderr)
            return 2
        targets = discovered

    targets = _deduplicate(targets)
    anchor_cache: dict[Path, set[str] | None] = {}
    results = []
    for target in targets:
        try:
            results.append(scan_file(target, root, anchor_cache))
        except OSError as exc:
            print(
                f"{INPUT_ERROR}: cannot read {_display(target, root)}: {exc}",
                file=sys.stderr,
            )
            return 2
    checked = sum(result.checked for result in results)
    skipped = sum(result.skipped for result in results)
    problems = [problem for result in results for problem in result.problems]

    allowlist_active = args.allowlist is not None
    allowlist: set[str] = set()
    if args.allowlist is not None:
        allowlist_path = Path(args.allowlist)
        if not allowlist_path.is_absolute():
            allowlist_path = root / allowlist_path
        checked_sources = {result.source for result in results}
        try:
            allowlist = _read_allowlist(
                allowlist_path.resolve(),
                root,
                checked_sources,
                full_scope=not args.path,
            )
        except AllowlistError as exc:
            print(f"{ALLOWLIST_ERROR}: {exc}", file=sys.stderr)
            return 2

    unlisted: list[Problem] = []
    matched: set[str] = set()
    for problem in problems:
        if problem.key in allowlist:
            matched.add(problem.key)
        else:
            unlisted.append(problem)
    stale = sorted(allowlist - matched)

    for problem in unlisted:
        print(problem, file=sys.stderr)
    for entry in stale:
        print(f"{entry}: {STALE_ERROR}: no such problem", file=sys.stderr)

    if args.report:
        unlisted_keys = {problem.key for problem in unlisted}
        for result in results:
            count = sum(
                1 for problem in result.problems if problem.key in unlisted_keys
            )
            if result.checked or result.skipped:
                print(
                    f"{result.source}: {result.checked} anchor link(s), "
                    f"{count} problem(s), {result.skipped} skipped"
                )

    summary = (
        f"anchor-check: checked {checked} anchor link(s) in "
        f"{len(targets)} file(s); {len(unlisted)} problem(s); "
        f"skipped {skipped} out-of-scope link(s)"
    )
    if allowlist_active:
        summary += f"; allowlist {len(allowlist)} entries, {len(stale)} stale"
    print(summary)
    if args.report:
        return 0
    return 1 if unlisted or stale else 0


if __name__ == "__main__":
    sys.exit(main())
