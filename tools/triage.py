#!/usr/bin/env python3
"""Turn a loader log into a compact, honest one-page verdict."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

BEHAVIOR_RE = re.compile(r"^BEHAVIOR call #(\d+) (\S+) hr=0x([0-9a-fA-F]+)")
STREAM_RE = re.compile(
    r"^D3D12-STREAM after close: lists=(\d+).*?calls=(\d+) draws=(\d+) "
    r"dispatches=(\d+) copies=(\d+)"
)
REMOVAL_RE = re.compile(
    r"^DEVICE-REMOVED first=(true|false)\s+label=(\S+)\s+reason=(\S+)"
)
BREAKPOINT_RE = re.compile(
    r"^BREAKPOINT rip=(0x[0-9a-fA-F]+)(?:\s+(\S+))?"
)
MISSING_RE = re.compile(r"^MISSING-D3D12\s+(.+?)\s+from\s+(\S+)\s+->\s+(\S+)")
MISSING_CALL_RE = re.compile(
    r"^MISSING-CALL\s+([^!\s]+)!(\S+)\s+from\s+(\S+)\s+->\s+(\S+)"
)
REBUILD_RE = re.compile(r"^SHADER-REBUILD\b")
FENCE_RE = re.compile(r"^FENCE-ORACLE\b")


def parse_hr(text: str) -> str:
    return f"0x{int(text, 16) & 0xFFFFFFFF:08x}"


def analyse(lines):
    behaviors = []
    removals = []
    missing = []
    missing_calls = []
    breakpoints = []
    devices = []
    queues = []
    fences = []
    pso_objects = 0
    pso_failed = 0
    rebuilds = 0
    stream = None
    shader_verify = []

    for line_no, raw in enumerate(lines, 1):
        line = raw.rstrip("\r\n")
        match = BEHAVIOR_RE.match(line)
        if match:
            behaviors.append(
                {
                    "line": line_no,
                    "call": int(match.group(1)),
                    "method": match.group(2),
                    "hr": parse_hr(match.group(3)),
                }
            )
            continue
        match = STREAM_RE.match(line)
        if match:
            stream = {
                "lists": int(match.group(1)),
                "calls": int(match.group(2)),
                "draws": int(match.group(3)),
                "dispatches": int(match.group(4)),
                "copies": int(match.group(5)),
            }
            continue
        match = REMOVAL_RE.match(line)
        if match:
            removals.append(
                {
                    "line": line_no,
                    "first": match.group(1) == "true",
                    "label": match.group(2),
                    "reason": parse_hr(match.group(3)),
                }
            )
            continue
        match = BREAKPOINT_RE.match(line)
        if match:
            described = match.group(2) or ""
            module_offset = re.match(r"^(\S+)\+0x([0-9a-fA-F]+)$", described)
            if module_offset:
                module = module_offset.group(1)
                offset = f"0x{int(module_offset.group(2), 16):x}"
            else:
                # boot::describe() returns bare hex when RIP is outside the
                # mapped title modules; keep that raw value rather than dropping
                # the breakpoint.
                module = described or "unknown"
                offset = ""
            breakpoints.append(
                {
                    "line": line_no,
                    "rip": match.group(1),
                    "module": module,
                    "offset": offset,
                }
            )
            continue
        match = MISSING_RE.match(line)
        if match:
            missing.append(
                {
                    "line": line_no,
                    "call": match.group(1),
                    "from": match.group(2),
                    "result": match.group(3),
                }
            )
            continue
        match = MISSING_CALL_RE.match(line)
        if match:
            call = f"{match.group(1)}!{match.group(2)}"
            missing_calls.append(
                {
                    "line": line_no,
                    "call": call,
                    "from": match.group(3),
                    "result": match.group(4),
                }
            )
            continue
        if line.startswith("D3D12-DEVICE"):
            devices.append(line)
        elif line.startswith("D3D12-QUEUE"):
            queues.append(line)
        elif line.startswith("D3D12-PSO"):
            if " failed" in line:
                pso_failed += 1
            elif " object=" in line:
                pso_objects += 1
        elif REBUILD_RE.match(line):
            rebuilds += 1
        elif FENCE_RE.match(line):
            fences.append(line)
        elif line.startswith("SHADER-VERIFY"):
            shader_verify.append(line)

    first = next((removal for removal in removals if removal["first"]), None)
    if first is not None:
        earlier = [call for call in behaviors if call["line"] < first["line"]][-5:]
    else:
        earlier = []
    nonzero = [call for call in behaviors if call["hr"] != "0x00000000"]
    nonzero_counts = {}
    for call in nonzero:
        key = (call["method"], call["hr"])
        nonzero_counts[key] = nonzero_counts.get(key, 0) + 1

    def is_notimpl(result: str) -> bool:
        if result.upper() == "E_NOTIMPL":
            return True
        try:
            return parse_hr(result) == "0x80004001"
        except ValueError:
            return False

    exception = breakpoints[0] if breakpoints else None
    if first is not None and exception is not None and exception["line"] > first["line"]:
        verdict = "assert-after-removal"
    elif missing_calls:
        verdict = "E_NOTIMPL wall" if any(is_notimpl(item["result"]) for item in missing_calls) else "MISSING-CALL wall"
    elif any(item["result"] == "E_NOTIMPL" for item in missing) or any(
        call["hr"] == "0x80004001" for call in behaviors
    ):
        verdict = "E_NOTIMPL wall"
    elif first is None and exception is None and pso_objects:
        verdict = "clean-stop"
    else:
        verdict = "unknown"

    return {
        "run": {
            "devices": devices,
            "queues": queues,
            "pso_objects": pso_objects,
            "pso_failed": pso_failed,
            "rebuilds": rebuilds,
            "stream": stream,
            "fence_oracle": fences,
            "shader_verify": shader_verify,
        },
        "first_removal": (
            {
                **first,
                "calls_before": earlier,
            }
            if first is not None
            else None
        ),
        "last_calls": behaviors[-10:],
        "nonzero_hresults": [
            {"method": method, "hr": hr, "count": count}
            for (method, hr), count in sorted(
                nonzero_counts.items(), key=lambda item: (-item[1], item[0][0], item[0][1])
            )
        ],
        "exception": exception,
        "missing_calls": missing_calls,
        "verdict": verdict,
    }


def render_text(report):
    lines = []
    run = report["run"]
    if not run["pso_objects"] and not run["devices"] and not run["queues"] and run["stream"] is None:
        lines.append("run: not present")
    else:
        lines.append(f"run: devices={len(run['devices'])} queues={len(run['queues'])}")
        lines.append(
            f"  PSO objects={run['pso_objects']} failed={run['pso_failed']} rebuilds={run['rebuilds']}"
        )
        if run["stream"] is None:
            lines.append("  stream: not present")
        else:
            stream = run["stream"]
            lines.append(
                "  stream: lists={lists} calls={calls} draws={draws} "
                "dispatches={dispatches} copies={copies}".format(**stream)
            )
        if run["shader_verify"]:
            lines.append(f"  shader-verify: {len(run['shader_verify'])} line(s)")
        if run["fence_oracle"]:
            lines.append(f"  fence-oracle: {len(run['fence_oracle'])} line(s)")

    removal = report["first_removal"]
    if removal is None:
        lines.append("first removal: not present")
    else:
        lines.append(
            f"first removal: line={removal['line']} label={removal['label']} "
            f"reason={removal['reason']}"
        )
        if removal["calls_before"]:
            lines.append("  calls before:")
            for call in removal["calls_before"]:
                lines.append(f"    #{call['call']} {call['method']} {call['hr']}")
        else:
            lines.append("  calls before: not present")

    if not report["last_calls"]:
        lines.append("last calls: not present")
    else:
        lines.append("last calls:")
        for call in report["last_calls"]:
            lines.append(f"  #{call['call']} {call['method']} {call['hr']}")

    if not report["nonzero_hresults"]:
        lines.append("non-zero HRESULTs: not present")
    else:
        lines.append("non-zero HRESULTs:")
        for item in report["nonzero_hresults"]:
            lines.append(f"  {item['method']} {item['hr']} x{item['count']}")

    if report["missing_calls"]:
        lines.append("missing calls:")
        for item in report["missing_calls"]:
            lines.append(f"  {item['call']} from {item['from']} -> {item['result']}")

    exception = report["exception"]
    if exception is None:
        lines.append("exception: not present")
    elif exception["offset"]:
        lines.append(
            f"exception: rip={exception['rip']} {exception['module']}+{exception['offset']}"
        )
    else:
        lines.append(f"exception: rip={exception['rip']} {exception['module']}")

    lines.append(f"verdict: {report['verdict']}")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", nargs="?", help="loader log; stdin when omitted")
    parser.add_argument("--json", action="store_true", help="emit JSON instead of text")
    args = parser.parse_args()

    try:
        if args.path:
            lines = Path(args.path).read_text(encoding="utf-8").splitlines()
        else:
            lines = sys.stdin.read().splitlines()
    except OSError as exc:
        print(f"triage: {exc}", file=sys.stderr)
        return 2

    report = analyse(lines)
    if args.json:
        print(json.dumps(report, indent=2, sort_keys=True))
    else:
        print(render_text(report))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
