#!/usr/bin/env python3
"""Enumerate missing native (Cs) containers from a loader log and build an
offline pack manifest.

The loader logs two relevant lines:

    D3D12-PSO compute call #53 ... blake3=40f2f9ed6d702c11 node_mask=1 flags=0x0
    SHADER-PREPARE native console shader: native container <key> is not in the
      translation pack: pipeline <key> (Cs) is not in the pack ... blake3=... -> E_FAIL

The compute call line gives the node mask and flags that join the pack key;
the missing line gives the pack key and the shader hash. The dumped container
is named by the shader hash (RIPTIDE_SHADER_DUMP). The manifest is a TSV the
offline builder consumes:

    container<TAB>node_mask<TAB>flags<TAB>key<TAB>blake3<TAB>bytes<TAB>line

No runtime translation happens here; this only enumerates and joins.
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

PREPARE_RE = re.compile(
    r"SHADER-PREPARE native console shader: native container (?P<key>[0-9a-f]{64}) "
    r"is not in the translation pack: pipeline (?P=key) "
    r"\((?P<stage>\w+)\) is not in the pack"
    r".*?bytes=(?P<bytes>\d+)"
    r".*?blake3=(?P<blake3>[0-9a-f]+)"
)
COMPUTE_RE = re.compile(
    r"D3D12-PSO compute call #(?P<call>\d+).*?"
    r"blake3=(?P<blake3>[0-9a-f]+) "
    r"node_mask=(?P<node_mask>\d+) flags=(?P<flags>0x[0-9a-fA-F]+|\d+)"
)


def parse_prepare(lines) -> list[dict]:
    rows = []
    for number, line in enumerate(lines, 1):
        match = PREPARE_RE.search(line)
        if not match:
            continue
        rows.append(
            {
                "key": match.group("key"),
                "stage": match.group("stage"),
                "blake3": match.group("blake3"),
                "bytes": int(match.group("bytes")),
                "line": number,
            }
        )
    return rows


def parse_compute_calls(lines) -> dict[str, dict]:
    calls = {}
    for line in lines:
        match = COMPUTE_RE.search(line)
        if not match:
            continue
        calls[match.group("blake3")] = {
            "call": int(match.group("call")),
            "node_mask": int(match.group("node_mask")),
            "flags": int(match.group("flags"), 0),
        }
    return calls


def build_manifest(log_path: Path, dump_dir: Path | None) -> tuple[list[dict], dict]:
    lines = log_path.read_text(encoding="utf-8", errors="replace").splitlines()
    missing = parse_prepare(lines)
    calls = parse_compute_calls(lines)
    unique: dict[str, dict] = {}
    occurrences: dict[str, int] = {}
    for row in missing:
        occurrences[row["key"]] = occurrences.get(row["key"], 0) + 1
        unique.setdefault(row["key"], row)
    rows = []
    for key, row in unique.items():
        call = calls.get(row["blake3"])
        container = ""
        exists = False
        if dump_dir is not None:
            path = dump_dir / f"{row['blake3']}.bin"
            container = str(path)
            exists = path.is_file()
        rows.append(
            {
                "key": key,
                "stage": row["stage"],
                "blake3": row["blake3"],
                "bytes": row["bytes"],
                "line": row["line"],
                "occurrences": occurrences[key],
                "node_mask": call["node_mask"] if call else 0,
                "flags": call["flags"] if call else 0,
                "inferred": call is None,
                "container": container,
                "dump_present": exists,
            }
        )
    rows.sort(key=lambda item: (item["stage"], item["key"]))
    summary = {
        "log": str(log_path),
        "dump": str(dump_dir) if dump_dir is not None else "",
        "missing_lines": len(missing),
        "unique_keys": len(rows),
        "stages": {},
        "node_masks": {},
        "dumps_present": sum(1 for row in rows if row["dump_present"]),
        "dumps_missing": sum(1 for row in rows if not row["dump_present"]),
        "inferred_keys": sum(1 for row in rows if row["inferred"]),
    }
    for row in rows:
        summary["stages"][row["stage"]] = summary["stages"].get(row["stage"], 0) + 1
        key = f"{row['node_mask']}/{row['flags']:#x}"
        summary["node_masks"][key] = summary["node_masks"].get(key, 0) + 1
    return rows, summary


def write_manifest(rows: list[dict], path: Path) -> None:
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        handle.write("container\tnode_mask\tflags\tkey\tblake3\tbytes\tline\n")
        for row in rows:
            handle.write(
                f"{row['container']}\t{row['node_mask']}\t0x{row['flags']:x}\t"
                f"{row['key']}\t{row['blake3']}\t{row['bytes']}\t{row['line']}\n"
            )


def main(argv) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--log", required=True, help="loader stderr log")
    parser.add_argument("--dump", help="RIPTIDE_SHADER_DUMP directory")
    parser.add_argument("--manifest", help="write the offline pack manifest TSV")
    parser.add_argument("--json", help="write the report JSON")
    args = parser.parse_args(argv)
    log_path = Path(args.log)
    dump_dir = Path(args.dump) if args.dump else None
    if not log_path.is_file():
        print(f"missing-cs: log not found: {log_path}", file=sys.stderr)
        return 2
    rows, summary = build_manifest(log_path, dump_dir)
    print(
        "missing-cs: lines={missing_lines} unique={unique_keys} "
        "dumps={dumps_present}/{dumps_missing} inferred={inferred_keys} "
        "stages={stages} node_masks={node_masks}".format(**summary)
    )
    if args.manifest:
        write_manifest(rows, Path(args.manifest))
        print(f"missing-cs: manifest={args.manifest}")
    if args.json:
        Path(args.json).write_text(
            json.dumps({"summary": summary, "rows": rows}, indent=2) + "\n",
            encoding="utf-8",
        )
        print(f"missing-cs: json={args.json}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
