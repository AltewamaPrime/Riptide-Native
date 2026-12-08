#!/usr/bin/env python3
"""Generate the README progress image and its text fallback from docs/STATUS.md."""

from __future__ import annotations

import argparse
import datetime as dt
import html
import re
import sys
import tomllib
from pathlib import Path

START = "<!-- progress:start -->"
END = "<!-- progress:end -->"
# The generated panel carries non-ASCII separators; name them so a mojibake
# round-trip through a legacy console code page is visible in one place.
EM_DASH = "\u2014"
MIDDLE_DOT = "\u00b7"
STATES = ("done", "partial", "not-started")
MILESTONES = ("N0", "N1", "N2", "N3", "N4", "N5", "N6")
BLOCK_RE = re.compile(re.escape(START) + r".*?" + re.escape(END), re.S)
FENCE_RE = re.compile(r"```(?:toml)?\s*\n(.*?)```", re.S)
DEFAULT_STATUS = Path("docs/STATUS.md")
DEFAULT_SVG = Path("docs/status.svg")
DEFAULT_README = Path("README.md")


def parse_status(text: str) -> dict:
    match = BLOCK_RE.search(text)
    if not match:
        raise ValueError("STATUS.md has no progress block")
    fenced = FENCE_RE.search(match.group(0))
    payload = fenced.group(1) if fenced else match.group(0)
    try:
        data = tomllib.loads(payload)
    except tomllib.TOMLDecodeError as exc:
        raise ValueError(f"progress block is not TOML: {exc}") from exc
    return normalize(data.get("progress"))


def _counter(value, name: str) -> int:
    if not isinstance(value, int) or isinstance(value, bool) or value < 0:
        raise ValueError(f"{name} must be a non-negative integer")
    return value


def normalize(raw) -> dict:
    if not isinstance(raw, dict):
        raise ValueError("progress table is missing")
    milestones = raw.get("milestones")
    if not isinstance(milestones, dict):
        raise ValueError("progress.milestones is missing")
    if set(milestones) != set(MILESTONES):
        raise ValueError("progress.milestones must contain exactly N0-N6")
    for name in MILESTONES:
        if milestones[name] not in STATES:
            raise ValueError(
                f"{name} state must be one of {', '.join(STATES)}"
            )
    details = raw.get("detail", {})
    if not isinstance(details, dict):
        raise ValueError("progress.detail must be a table")
    for name, text in details.items():
        if name not in MILESTONES:
            raise ValueError(f"progress.detail has unknown milestone {name}")
        if not isinstance(text, str) or not text.strip() or "\n" in text:
            raise ValueError(f"{name} detail must be a non-empty one-line string")
        if len(text) > 64:
            raise ValueError(f"{name} detail exceeds 64 characters")
    tests = raw.get("tests")
    if not (
        (isinstance(tests, int) and not isinstance(tests, bool) and tests >= 0)
        or tests == "not measured"
    ):
        raise ValueError('tests must be a non-negative integer or "not measured"')
    return {
        "psos": _counter(raw.get("psos"), "psos"),
        "draws": _counter(raw.get("draws"), "draws"),
        "presents": _counter(raw.get("presents"), "presents"),
        "tests": tests,
        "milestones": {name: milestones[name] for name in MILESTONES},
        "detail": {name: details[name] for name in MILESTONES if name in details},
    }


def snapshot_date(today: dt.date | None = None) -> dt.date:
    return today or dt.date.today()


def parse_snapshot_date(value: str | None) -> dt.date:
    if value is None:
        return dt.date.today()
    try:
        return dt.date.fromisoformat(value)
    except ValueError as exc:
        raise ValueError(f"snapshot date must be YYYY-MM-DD: {value!r}") from exc


def counts(progress: dict) -> tuple[int, int, int]:
    states = list(progress["milestones"].values())
    return states.count("done"), states.count("partial"), states.count("not-started")


def render_svg(progress: dict, today: dt.date | None = None) -> str:
    today = snapshot_date(today)
    done, partial, not_started = counts(progress)
    percent = round(done * 100 / len(MILESTONES))
    rows = []
    details = progress.get("detail", {})
    for index, name in enumerate(MILESTONES):
        state = progress["milestones"][name]
        y = 160 + index * 38
        rows.append(f'<text x="24" y="{y + 5}" class="label">{name}</text>')
        rows.append(
            f'<rect x="92" y="{y - 13}" width="24" height="24" rx="4" '
            f'class="chip {state}"/>'
        )
        rows.append(f'<text x="128" y="{y + 5}" class="state">{state}</text>')
        if name in details:
            text = html.escape(details[name])
            fit = ' textLength="504" lengthAdjust="spacingAndGlyphs"' if len(details[name]) > 52 else ''
            rows.append(f'<text x="128" y="{y + 20}" class="detail"{fit}>{text}</text>')
    tests = html.escape(str(progress["tests"]))
    caveat = f"{done} done, {partial} partial, {not_started} not started"
    description = (
        f"{done} of 7 milestones done; {partial} partial, {not_started} not started. "
        f"PSOs {progress['psos']}, draws {progress['draws']}, "
        f"presents {progress['presents']}, tests {tests}."
    )
    return f"""<svg xmlns="http://www.w3.org/2000/svg" width="640" height="480" viewBox="0 0 640 480" role="img" aria-labelledby="progress-title progress-desc">
  <title id="progress-title">Riptide Native progress</title>
  <desc id="progress-desc">{html.escape(description)}</desc>
  <style>
    .card {{ fill: #ffffff; }}
    .text {{ fill: #1f2328; }}
    .muted {{ fill: #57606a; }}
    .done {{ fill: #1f883d; }}
    .partial {{ fill: #bf8700; }}
    .not-started {{ fill: #8c959f; }}
    .title {{ font-size: 24px; font-weight: 700; fill: #1f2328; }}
    .percent {{ font-size: 52px; font-weight: 700; fill: #1f2328; }}
    .big {{ font-size: 22px; font-weight: 600; fill: #1f2328; }}
    .muted-text {{ font-size: 20px; fill: #57606a; }}
    .label {{ font-size: 22px; font-weight: 600; fill: #1f2328; }}
    .state {{ font-size: 20px; fill: #1f2328; }}
    .detail {{ font-size: 18px; fill: #57606a; }}
    .stats {{ font-size: 20px; font-weight: 600; fill: #1f2328; }}
  </style>
  <rect class="card" x="0" y="0" width="640" height="480" rx="16" fill="#ffffff"/>
  <text x="24" y="34" class="text title">Riptide Native progress</text>
  <text x="24" y="92" class="text percent">{percent}%</text>
  <text x="190" y="88" class="text big">{done}/7 milestones done</text>
  <text x="24" y="122" class="muted muted-text">{caveat}</text>
  {''.join(rows)}
  <text x="24" y="434" class="text stats">PSOs {progress['psos']}  |  draws {progress['draws']}  |  presents {progress['presents']}  |  tests {tests}</text>
  <text x="24" y="462" class="muted muted-text">Snapshot {today.isoformat()}</text>
</svg>
"""


def render_readme(progress: dict, today: dt.date | None = None) -> str:
    today = snapshot_date(today)
    done, partial, not_started = counts(progress)
    return (
        f"{START}\n"
        "![Riptide Native progress](docs/status.svg)\n\n"
        f"**{done}/7 milestones done** {EM_DASH} {partial} partial, {not_started} not started. "
        f"PSOs: {progress['psos']}; draws: {progress['draws']}; "
        f"presents: {progress['presents']}; tests: {progress['tests']}. "
        f"Snapshot: {today.isoformat()}."
        + (
            "\nDetails: "
            + "; ".join(f"{name}: {text}" for name, text in progress['detail'].items())
            + "."
            if progress.get("detail")
            else ""
        )
        + f"\n{END}"
    )


def update_readme(text: str, block: str) -> str:
    if not BLOCK_RE.search(text):
        raise ValueError("README.md has no progress block")
    return BLOCK_RE.sub(lambda _match: block, text, count=1)


def write_text(path: Path, text: str) -> None:
    """Write generated text as UTF-8 with LF, whatever the host locale is.

    ``Path.write_text`` without these two arguments takes the newline
    translation from the platform (and the encoding when a caller omits it), so
    a Windows regeneration wrote CRLF and, through a cp1252 console, turned the
    panel's em dash and middle dot into their double-encoded forms.
    """
    path.parent.mkdir(parents=True, exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write(text)


def load_status(path: Path) -> dict:
    return parse_status(Path(path).read_text(encoding="utf-8"))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--status", default=str(DEFAULT_STATUS))
    parser.add_argument("--svg", default=str(DEFAULT_SVG))
    parser.add_argument("--readme", default=str(DEFAULT_README))
    parser.add_argument("--check", action="store_true")
    parser.add_argument(
        "--snapshot-date",
        default=None,
        help="YYYY-MM-DD; defaults to today locally, the workflow passes the STATUS commit date",
    )
    args = parser.parse_args()

    try:
        progress = load_status(Path(args.status))
        today = parse_snapshot_date(args.snapshot_date)
    except (OSError, ValueError) as exc:
        print(f"progress: {exc}", file=sys.stderr)
        return 2
    svg = render_svg(progress, today)
    block = render_readme(progress, today)
    svg_path = Path(args.svg)
    readme_path = Path(args.readme)

    if args.check:
        errors = []
        try:
            if svg_path.read_text(encoding="utf-8") != svg:
                errors.append(f"{svg_path} is stale")
        except OSError as exc:
            errors.append(f"{svg_path}: {exc}")
        try:
            if update_readme(readme_path.read_text(encoding="utf-8"), block) != readme_path.read_text(encoding="utf-8"):
                errors.append(f"{readme_path} progress block is stale")
        except (OSError, ValueError) as exc:
            errors.append(f"{readme_path}: {exc}")
        for error in errors:
            print(f"progress: {error}", file=sys.stderr)
        if errors:
            return 1
        print("progress: up to date")
        return 0

    svg_path.parent.mkdir(parents=True, exist_ok=True)
    write_text(svg_path, svg)
    text = readme_path.read_text(encoding="utf-8")
    write_text(readme_path, update_readme(text, block))
    print(f"progress: wrote {svg_path} and {readme_path}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
