#!/usr/bin/env python3
"""End-to-end test for the offline capture tools.

Run with python tools/capture-e2e.test.py.

Builds a temporary capture root holding four tiny synthetic PNGs, a valid
`*.compare.json`, and an over-threshold `*.compare.json`, then runs
`tools/visual-regressions.py --captures` and `tools/capture-report.py --dir`
against the same tree. Flipping the valid report's `pass` flag and deleting a
referenced PNG each run the tools again and require exit 1 with the tool's
named error. Nothing is written outside the temporary directory.
"""

import json
import os
import struct
import subprocess
import sys
import tempfile
import zlib


_TOOLS_DIR = os.path.dirname(os.path.abspath(__file__))
_VISUAL = os.path.join(_TOOLS_DIR, "visual-regressions.py")
_REPORT = os.path.join(_TOOLS_DIR, "capture-report.py")

_ID_FIELDS = ("id", "title", "owner", "status", "expected", "actual")


def _png_bytes(width=1, height=1, rgb=(255, 0, 0)):
    """Return a valid 8-bit RGB PNG made from scratch, without a dependency."""
    def chunk(kind, payload):
        crc = zlib.crc32(kind + payload) & 0xFFFFFFFF
        return (
            struct.pack(">I", len(payload))
            + kind
            + payload
            + struct.pack(">I", crc)
        )

    row = b"\x00" + bytes(rgb) * width
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return (
        b"\x89PNG\r\n\x1a\n"
        + chunk(b"IHDR", header)
        + chunk(b"IDAT", zlib.compress(row * height, 9))
        + chunk(b"IEND", b"")
    )


def _entry(ident):
    return {
        "id": ident,
        "title": f"synthetic {ident} capture",
        "owner": "capture-e2e",
        "status": "open",
        "expected": f"{ident}-ref.png",
        "actual": f"{ident}-actual.png",
    }


def _report(ident, psnr_db, threshold_db, passed, differing_pixels):
    return {
        "id": ident,
        "width": 1,
        "height": 1,
        "exact": False,
        "psnr_db": psnr_db,
        "differing_pixels": differing_pixels,
        "bbox": [0, 0, 1, 1],
        "threshold_db": threshold_db,
        "pass": passed,
    }


def _write_json(path, payload):
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        json.dump(payload, handle, indent=2)
        handle.write("\n")


def _write_list(path, entries):
    lines = []
    for entry in entries:
        lines.append("[[regression]]")
        for field in _ID_FIELDS:
            lines.append(f"{field} = {json.dumps(entry[field], ensure_ascii=False)}")
        lines.append("")
    with open(path, "w", encoding="utf-8", newline="\n") as handle:
        handle.write("\n".join(lines))


def _temporary_root():
    base = os.environ.get("TMPDIR")
    if base:
        return tempfile.TemporaryDirectory(dir=base)
    return tempfile.TemporaryDirectory()


def _build_fixture(root):
    captures = os.path.join(root, "captures")
    reports = os.path.join(root, "reports")
    valid_reports = os.path.join(root, "valid-reports")
    for directory in (captures, reports, valid_reports):
        os.makedirs(directory)

    for ident, rgb in (("valid", (255, 0, 0)), ("over", (0, 0, 255))):
        for role in ("ref", "actual"):
            with open(os.path.join(captures, f"{ident}-{role}.png"), "wb") as handle:
                handle.write(_png_bytes(rgb=rgb))

    valid_entry = _entry("valid")
    over_entry = _entry("over")
    list_path = os.path.join(root, "captures.toml")
    valid_list_path = os.path.join(root, "valid.toml")
    _write_list(list_path, [valid_entry, over_entry])
    _write_list(valid_list_path, [valid_entry])

    valid_payload = _report("valid", 40.0, 30.0, True, 0)
    over_payload = _report("over", 20.0, 30.0, False, 1)
    _write_json(os.path.join(reports, "valid.compare.json"), valid_payload)
    _write_json(os.path.join(reports, "over.compare.json"), over_payload)
    _write_json(os.path.join(valid_reports, "valid.compare.json"), valid_payload)

    return {
        "root": root,
        "captures": captures,
        "reports": reports,
        "valid_reports": valid_reports,
        "list": list_path,
        "valid_list": valid_list_path,
    }


def _run(script, *args):
    return subprocess.run(
        [sys.executable, script, *args],
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )


def _require(condition, message):
    if not condition:
        raise AssertionError(message)


def _summary(stdout):
    return [line for line in stdout.splitlines() if line.strip()]


def _display(text, root):
    return text.replace(root, "<tmp>").replace(os.sep, "/")


def _case_both_tools(fixture):
    visual = _run(_VISUAL, "--list", fixture["list"], "--captures", fixture["captures"])
    _require(
        visual.returncode == 0,
        f"visual-regressions exited {visual.returncode}: {visual.stderr.strip()}",
    )
    _require("regressions: 2" in visual.stdout, f"unexpected stdout: {visual.stdout!r}")
    _require(visual.stderr == "", f"unexpected stderr: {visual.stderr!r}")

    report = _run(_REPORT, "--list", fixture["list"], "--dir", fixture["reports"])
    _require(
        report.returncode == 1,
        f"expected capture-report exit 1 for an over-threshold report, got {report.returncode}",
    )
    expected = [
        "compared: 2",
        "exact: 0",
        "within threshold: 1",
        "over threshold: 1",
        "missing: 0",
    ]
    _require(_summary(report.stdout) == expected, f"unexpected stdout: {report.stdout!r}")
    _require(report.stderr == "", f"unexpected stderr: {report.stderr!r}")
    return (
        "visual-regressions exit 0; capture-report exit 1; "
        "compared: 2, within threshold: 1, over threshold: 1"
    )


def _case_valid_report(fixture):
    result = _run(
        _REPORT,
        "--list",
        fixture["valid_list"],
        "--dir",
        fixture["valid_reports"],
    )
    _require(
        result.returncode == 0,
        f"capture-report exited {result.returncode}: {result.stderr.strip()}",
    )
    expected = [
        "compared: 1",
        "exact: 0",
        "within threshold: 1",
        "over threshold: 0",
        "missing: 0",
    ]
    _require(_summary(result.stdout) == expected, f"unexpected stdout: {result.stdout!r}")
    _require(result.stderr == "", f"unexpected stderr: {result.stderr!r}")
    return "exit 0; compared: 1, within threshold: 1"


def _case_flipped_pass(fixture):
    path = os.path.join(fixture["valid_reports"], "valid.compare.json")
    with open(path, "r", encoding="utf-8") as handle:
        payload = json.load(handle)
    payload["pass"] = False
    _write_json(path, payload)

    result = _run(
        _REPORT,
        "--list",
        fixture["valid_list"],
        "--dir",
        fixture["valid_reports"],
    )
    _require(result.returncode == 1, f"expected exit 1, got {result.returncode}")
    named = f"{path}: pass must match psnr_db vs threshold_db"
    _require(result.stderr == named + "\n", f"expected {named!r}, got {result.stderr!r}")
    _require("compared: 0" in result.stdout, f"unexpected stdout: {result.stdout!r}")
    _require("missing: 1" in result.stdout, f"unexpected stdout: {result.stdout!r}")
    return f"exit 1; {_display(named, fixture['root'])}"


def _case_deleted_png(fixture):
    os.remove(os.path.join(fixture["captures"], "valid-ref.png"))
    result = _run(_VISUAL, "--list", fixture["list"], "--captures", fixture["captures"])
    _require(result.returncode == 1, f"expected exit 1, got {result.returncode}")
    named = "['valid'] expected: file not found under captures root: 'valid-ref.png'"
    _require(result.stderr == named + "\n", f"expected {named!r}, got {result.stderr!r}")
    _require(result.stdout == "", f"unexpected stdout: {result.stdout!r}")
    return f"exit 1; {named}"


_CASES = (
    ("both tools run on one fixture tree", _case_both_tools),
    ("capture-report accepts the valid report", _case_valid_report),
    ("flipping pass fails with the named error", _case_flipped_pass),
    ("deleting a referenced PNG fails with the named error", _case_deleted_png),
)


def main():
    failed = 0
    for name, case in _CASES:
        try:
            with _temporary_root() as root:
                fixture = _build_fixture(root)
                detail = case(fixture)
        except AssertionError as exc:
            failed += 1
            print(f"FAIL {name}: {exc}")
            continue
        except Exception as exc:
            failed += 1
            print(f"FAIL {name}: unexpected {type(exc).__name__}: {exc}")
            continue
        print(f"PASS {name}: {detail}")

    passed = len(_CASES) - failed
    print(f"capture-e2e: {len(_CASES)} case(s): {passed} passed, {failed} failed")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
