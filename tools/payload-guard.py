#!/usr/bin/env python3
"""Block game payloads and oversized files in a change.

The path list comes from positional arguments or ``--diff-from <rev>``. A path
fails with a named error when:

  PAYLOAD_GUARD_EXTENSION  the extension is a game or derived payload;
  PAYLOAD_GUARD_OVERSIZED  it is larger than 5 MB and not size-allowlisted;
  PAYLOAD_GUARD_MAGIC      its first bytes are a PE image or an archive.

Under the instruction-fixture prefix (compared against the git work tree top as
well as the given root) a file also fails with a named error when:

  PAYLOAD_GUARD_FIXTURE_FILE   it is not a .txt or .md file;
  PAYLOAD_GUARD_FIXTURE_SIZE   it is larger than 4 KiB;
  PAYLOAD_GUARD_FIXTURE_WORDS  a words: line carries more than two dwords or
                               repeats the 0x prefix;
  PAYLOAD_GUARD_FIXTURE_MAGIC  it contains a DXBC, DXIL, ACCC or XEX2 magic.

The extension set is the single constant GAME_PAYLOAD_EXTENSIONS. It mirrors
the game/derived payload entries in .gitignore and adds the archive formats
named in #942. Test fixtures are built in a temp directory; no game data or
binary fixtures live in this repository.
"""

from __future__ import annotations

import argparse
import os
from pathlib import Path
import subprocess
import sys

MAX_BYTES = 5_000_000
MAGIC_READ_BYTES = 512

# Hand-assembled instruction fixtures. They are text only: a container or a
# dump must never hide under this prefix. The caps are per fixture, not per
# case, so a whole file stays reviewable in a pull request.
FIXTURE_PREFIX = "crates/riptide-shader/tests/fixtures/instructions/"
FIXTURE_EXTENSIONS = frozenset({".txt", ".md"})
FIXTURE_MAX_BYTES = 4 * 1024
FIXTURE_MAX_WORDS = 2
FIXTURE_MAGICS = (b"DXBC", b"DXIL", b"ACCC", b"XEX2")

# One constant for the extension rule. .gitignore is the source of truth for
# the repository's game/derived payload coverage; the test fails if any
# extension here loses its .gitignore line. Add an archive type to both files
# in the same change.
GAME_PAYLOAD_EXTENSIONS = frozenset(
    {
        ".bin",
        ".hsh",
        ".fingerprint",
        ".xvd",
        ".xex",
        ".xvc",
        ".rpf",
        ".pak",
        ".pak2",
        ".sga",
        ".wad",
        ".bik",
        ".bk2",
        ".dll",
        ".pdb",
    }
)

# Exact repository-relative paths of evidence PNGs that already exceed the cap.
# Record the reviewed size; never add a wildcard or a directory pattern.
SIZE_ALLOWLIST = {}

# A leading signature is enough to reject a renamed binary. PE comes first so
# an MZ file is named as a PE rather than as a generic archive.
MAGIC_SIGNATURES = (
    (b"MZ", "PE"),
    (b"PK\x03\x04", "ZIP archive"),
    (b"PK\x05\x06", "ZIP archive"),
    (b"PK\x07\x08", "ZIP archive"),
    (b"Rar!\x1a\x07", "RAR archive"),
    (b"7z\xbc\xaf\x27\x1c", "7z archive"),
    (b"\x1f\x8b", "gzip archive"),
    (b"BZh", "bzip2 archive"),
    (b"\xfd7zXZ\x00", "xz archive"),
    (b"\x28\xb5\x2f\xfd", "zstd archive"),
    (b"MSCF", "CAB archive"),
    (b"\xd0\xcf\x11\xe0\xa1\xb1\x1a\xe1", "OLE compound file"),
    (b"XEX2", "XEX executable"),
)

EXTENSION_ERROR = "PAYLOAD_GUARD_EXTENSION"
OVERSIZED_ERROR = "PAYLOAD_GUARD_OVERSIZED"
MAGIC_ERROR = "PAYLOAD_GUARD_MAGIC"
MISSING_ERROR = "PAYLOAD_GUARD_MISSING"
FIXTURE_FILE_ERROR = "PAYLOAD_GUARD_FIXTURE_FILE"
FIXTURE_SIZE_ERROR = "PAYLOAD_GUARD_FIXTURE_SIZE"
FIXTURE_WORDS_ERROR = "PAYLOAD_GUARD_FIXTURE_WORDS"
FIXTURE_MAGIC_ERROR = "PAYLOAD_GUARD_FIXTURE_MAGIC"


class GuardError(Exception):
    """The guard could not build its input list."""


class Problem:
    __slots__ = ("code", "path", "detail")

    def __init__(self, code, path, detail):
        self.code = code
        self.path = path
        self.detail = detail

    def __str__(self):
        return f"{self.code}: {self.path}: {self.detail}"


def _normalise_allowlist(entries):
    normalised = {}
    for key, value in entries.items():
        text = str(key).replace("\\", "/")
        while text.startswith("./"):
            text = text[2:]
        normalised[text] = int(value)
    return normalised


def _relative(path, root):
    try:
        return path.relative_to(root).as_posix()
    except ValueError:
        return path.as_posix()


def _display(raw, path, root):
    if not Path(raw).is_absolute():
        return Path(raw).as_posix()
    return _relative(path, root)


def _check_fixture(path, display, relative):
    """Checks that apply only under the instruction-fixture prefix."""
    problems = []
    suffix = path.suffix.lower()
    if suffix not in FIXTURE_EXTENSIONS:
        problems.append(
            Problem(
                FIXTURE_FILE_ERROR,
                display,
                f"extension {suffix or '(none)'} is not .txt or .md under "
                f"{FIXTURE_PREFIX}",
            )
        )

    data = path.read_bytes()
    if len(data) > FIXTURE_MAX_BYTES:
        problems.append(
            Problem(
                FIXTURE_SIZE_ERROR,
                display,
                f"{len(data)} bytes exceeds the {FIXTURE_MAX_BYTES}-byte "
                "instruction-fixture limit",
            )
        )

    for number, line in enumerate(data.splitlines(), 1):
        line = line.strip().removeprefix(b"\xef\xbb\xbf").lstrip()
        key, separator, rest = line.partition(b":")
        if separator and key.strip().lower() == b"words":
            dwords = rest.split()
            if len(dwords) > FIXTURE_MAX_WORDS:
                problems.append(
                    Problem(
                        FIXTURE_WORDS_ERROR,
                        display,
                        f"line {number} has {len(dwords)} dwords; at most "
                        f"{FIXTURE_MAX_WORDS} per words: line",
                    )
                )
            for word in dwords:
                if word.lower().startswith(b"0x0x"):
                    problems.append(
                        Problem(
                            FIXTURE_WORDS_ERROR,
                            display,
                            f"line {number} repeats the 0x prefix in "
                            f"{word.decode('ascii', 'replace')}",
                        )
                    )
                    break

    for magic in FIXTURE_MAGICS:
        if magic in data:
            problems.append(
                Problem(
                    FIXTURE_MAGIC_ERROR,
                    display,
                    f"contains {magic.decode('ascii')} magic "
                    f"{magic!r} under {FIXTURE_PREFIX}",
                )
            )
    return problems


def _check_file(path, display, relative, fixture_relative, allowlist):
    problems = []
    suffix = path.suffix.lower()
    if suffix in GAME_PAYLOAD_EXTENSIONS:
        problems.append(
            Problem(
                EXTENSION_ERROR,
                display,
                f"extension {suffix} is a game or derived payload",
            )
        )

    size = path.stat().st_size
    limit = allowlist.get(relative)
    allowed = limit is not None and size <= limit
    if size > MAX_BYTES and not allowed:
        detail = f"{size} bytes exceeds the {MAX_BYTES}-byte limit"
        if limit is not None:
            detail += f" (allowlist records {limit} bytes)"
        problems.append(Problem(OVERSIZED_ERROR, display, detail))

    with path.open("rb") as handle:
        head = handle.read(MAGIC_READ_BYTES)
    for magic, label in MAGIC_SIGNATURES:
        if head.startswith(magic):
            problems.append(
                Problem(MAGIC_ERROR, display, f"starts with {label} magic {magic!r}")
            )
            break
    if fixture_relative.startswith(FIXTURE_PREFIX):
        problems.extend(_check_fixture(path, display, fixture_relative))
    return problems


def check_paths(paths, root=None, size_allowlist=None):
    """Return every Problem for the given paths, relative to root.

    The fixture prefix is also tested against the git work tree top, so a path
    passed relative to a nested directory still gets the fixture rules.
    """
    root = Path.cwd() if root is None else Path(root)
    root = root.resolve()
    top = _git_toplevel(root)
    entries = SIZE_ALLOWLIST if size_allowlist is None else size_allowlist
    allowlist = _normalise_allowlist(entries)

    problems = []
    for raw in paths:
        candidate = Path(raw)
        if not candidate.is_absolute():
            candidate = root / candidate
        candidate = candidate.resolve()
        display = _display(raw, candidate, root)
        if not candidate.is_file():
            problems.append(Problem(MISSING_ERROR, display, "no such regular file"))
            continue
        relative = _relative(candidate, root)
        fixture_relative = relative
        if top is not None:
            from_top = _relative(candidate, top)
            if from_top.startswith(FIXTURE_PREFIX):
                fixture_relative = from_top
        problems.extend(
            _check_file(candidate, display, relative, fixture_relative, allowlist)
        )
    return problems


def _run_git(root, arguments):
    try:
        completed = subprocess.run(
            ["git", "-C", str(root), *arguments],
            capture_output=True,
            check=False,
        )
    except OSError as exc:
        raise GuardError(f"cannot start git: {exc}") from exc
    if completed.returncode != 0:
        detail = os.fsdecode(completed.stderr).strip().splitlines()
        reason = detail[-1] if detail else f"git exited {completed.returncode}"
        raise GuardError(reason)
    return completed.stdout


def _git_toplevel(root):
    """Return the work tree top for root, or None when root is not in one."""
    try:
        raw = _run_git(root, ["rev-parse", "--show-toplevel"])
    except GuardError:
        return None
    return Path(os.fsdecode(raw).strip()).resolve()


def git_diff_paths(rev, root):
    """Return the root and the added, copied, modified, renamed or type-changed paths.

    Git reports a type change (regular file to symlink or the reverse) as T, so
    it is included rather than silently skipped.
    """
    top_raw = _run_git(root, ["rev-parse", "--show-toplevel"])
    top = Path(os.fsdecode(top_raw).strip()).resolve()
    diff_raw = _run_git(
        top,
        ["diff", "--name-only", "--diff-filter=ACMRT", "-z", f"{rev}...HEAD"],
    )
    paths = [
        path
        for path in os.fsdecode(diff_raw).split("\0")
        if path
    ]
    return top, paths


def build_parser():
    parser = argparse.ArgumentParser(
        description="Block game payloads and oversized files in a change.",
    )
    parser.add_argument(
        "paths",
        nargs="*",
        help="file paths to check (relative to the working directory or --root)",
    )
    parser.add_argument(
        "--diff-from",
        metavar="REV",
        help=(
            "check added, copied, modified, renamed or type-changed paths "
            "in REV...HEAD"
        ),
    )
    parser.add_argument(
        "--root",
        metavar="DIR",
        help="repository root for relative paths (default: current directory)",
    )
    return parser


def main(argv=None):
    parser = build_parser()
    args = parser.parse_args(argv)

    base = Path(args.root).resolve() if args.root else Path.cwd().resolve()
    if not base.is_dir():
        print(f"PAYLOAD_GUARD_ROOT: {base} is not a directory", file=sys.stderr)
        return 2

    root = base
    paths = []
    for raw in args.paths:
        path = Path(raw)
        paths.append(str(path if path.is_absolute() else base / path))

    if args.diff_from:
        try:
            root, changed = git_diff_paths(args.diff_from, base)
        except GuardError as exc:
            print(f"PAYLOAD_GUARD_DIFF: {exc}", file=sys.stderr)
            return 2
        paths.extend(str(root / path) for path in changed)
    elif not paths:
        parser.error("give at least one path or --diff-from <rev>")

    problems = check_paths(paths, root=root)
    for problem in problems:
        print(problem, file=sys.stderr)
    print(f"payload-guard: checked {len(paths)} path(s); {len(problems)} problem(s)")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())
