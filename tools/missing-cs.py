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

`--slot67` parses the slot-67 console miss instead:

    D3D12-PSO slot67 is not in the pack: native container <key> is not in the
      translation pack: pipeline <key> (Cs) is not in the pack
      (requested_mask=1 keyed_mask=1 flags=0x0)

The slot-67 miss names the key, stage, masks and flags but not the shader
hash, so it joins the `D3D12-PSO slot67 call #N ... blake3=<hash>` line that
precedes it; that line is written only for the first calls or under
RIPTIDE_PSO67_LOG. Slot-67 rows are written in the shape
`native_pack --merge-manifest` parses (`container`, `node_mask`, `flags`, and
the expected key), because that builder rejects the seven-column report above.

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
GRAPHICS_PREPARE_RE = re.compile(
    r"D3D12-PSO graphics (?P<stage>(?i:VS|PS|MS)) native console shader: "
    r"native container (?P<key>[0-9a-f]{64}) is not in the translation pack: "
    r"pipeline (?P=key) \((?P<shader>Vs|Ps|Ms)\) is not in the pack"
)
GRAPHICS_DUMP_RE = re.compile(
    r"SHADER-GRAPHICS stage=(?P<stage>Vs|Ps|Ms) bytes=(?P<bytes>\d+) "
    r"blake3=(?P<blake3>[0-9a-f]+) key=(?P<key>[0-9a-f]{64})"
)
# Slot 67 (`Device.ConsolePipeline`) asks `native_pack::translated(container, 1,
# 0)` and prints the refusal behind `D3D12-PSO slot67 is not in the pack:`. The
# pack-miss arm of that error names the key, the stage and the masks/flags the
# lookup used; the other arms (no stage, unset pack) name only the key. The
# container itself is dumped as `<blake3[:16]>.bin`, so the miss alone cannot
# name the file: the call line below carries the hash, and it is written only
# for the first calls or under RIPTIDE_PSO67_LOG.
SLOT67_MISS_RE = re.compile(
    r"D3D12-PSO slot67 is not in the pack: native container (?P<key>[0-9a-f]{64}) "
    r"is not in the translation pack"
    r"(?:: pipeline (?P<pipeline>[0-9a-f]{64}) "
    r"\((?P<stage>\w+)\) is not in the pack "
    r"\(requested_mask=(?P<requested_mask>\d+) keyed_mask=(?P<node_mask>\d+) "
    r"flags=(?P<flags>0x[0-9a-fA-F]+|\d+)\))?"
)
SLOT67_CALL_RE = re.compile(
    r"D3D12-PSO slot67 call #(?P<call>\d+).*?"
    r"shader=\S+ bytes=(?P<bytes>\d+) .*?blake3=(?P<blake3>[0-9a-f]+)"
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


def parse_graphics(lines) -> tuple[dict[str, dict], dict[str, dict]]:
    missing: dict[str, dict] = {}
    dumps: dict[str, dict] = {}
    for number, line in enumerate(lines, 1):
        match = GRAPHICS_PREPARE_RE.search(line)
        if match:
            missing.setdefault(
                match.group("key"),
                {
                    "stage": match.group("shader"),
                    "key": match.group("key"),
                    "line": number,
                },
            )
            continue
        match = GRAPHICS_DUMP_RE.search(line)
        if match:
            dumps[match.group("key")] = {
                "stage": match.group("stage"),
                "blake3": match.group("blake3"),
                "bytes": int(match.group("bytes")),
                "line": number,
            }
    return missing, dumps


def parse_slot67(lines) -> list[dict]:
    """Every slot-67 pack miss, with the container hash of the call above it.

    The call line names no pack key and the miss names no blake3, so the join
    is by order: the miss is printed inside the call whose line precedes it.
    A call line is consumed by one miss so two refusals of the same call cannot
    claim the same container.
    """
    rows = []
    occurrences: dict[str, int] = {}
    pending: dict | None = None
    for number, line in enumerate(lines, 1):
        match = SLOT67_CALL_RE.search(line)
        if match:
            pending = {
                "call": int(match.group("call")),
                "blake3": match.group("blake3"),
                "bytes": int(match.group("bytes")),
            }
            continue
        match = SLOT67_MISS_RE.search(line)
        if not match:
            continue
        row = {
            "key": match.group("key"),
            "stage": match.group("stage") or "",
            # Slot 67 always asks the pack with (1, 0); the error prints the
            # masks it actually used when the miss came from the pack lookup.
            "node_mask": (
                int(match.group("node_mask")) if match.group("node_mask") else 1
            ),
            "flags": int(match.group("flags"), 0) if match.group("flags") else 0,
            "blake3": "",
            "bytes": 0,
            "line": number,
        }
        if pending is not None:
            row["blake3"] = pending["blake3"]
            row["bytes"] = pending["bytes"]
            pending = None
        occurrences[row["key"]] = occurrences.get(row["key"], 0) + 1
        rows.append(row)
    for row in rows:
        row["occurrences"] = occurrences[row["key"]]
    return rows


def build_slot67_manifest(
    log_path: Path,
    dump_dir: Path | None,
) -> tuple[list[dict], dict]:
    lines = log_path.read_text(encoding="utf-8", errors="replace").splitlines()
    rows = []
    for row in parse_slot67(lines):
        container = ""
        exists = False
        if dump_dir is not None and row["blake3"]:
            path = dump_dir / f"{row['blake3']}.bin"
            container = str(path)
            exists = path.is_file()
        rows.append(
            {
                "key": row["key"],
                "stage": row["stage"],
                "blake3": row["blake3"],
                "bytes": row["bytes"],
                "line": row["line"],
                "occurrences": row["occurrences"],
                "node_mask": row["node_mask"],
                "flags": row["flags"],
                "inferred": not row["blake3"],
                "container": container,
                "dump_present": exists,
            }
        )
    rows.sort(key=lambda item: (item["stage"], item["key"]))
    summary = {
        "log": str(log_path),
        "dump": str(dump_dir) if dump_dir is not None else "",
        "missing_lines": sum(row["occurrences"] for row in rows),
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


def build_graphics_manifest(
    log_path: Path,
    dump_dir: Path | None,
    include_undumped_missing: bool = True,
) -> tuple[list[dict], dict]:
    lines = log_path.read_text(encoding="utf-8", errors="replace").splitlines()
    missing, dumps = parse_graphics(lines)
    # Include every dumped graphics shader, not only the ones an error named:
    # the stream stops at the first missing stage, so the pixel shader is
    # dumped but never reached by the error line. The pack can hold extra
    # entries; duplicates are skipped.
    source = missing
    if dumps:
        source = dict(dumps)
        if include_undumped_missing:
            # A named miss without a dump line is still known-missing. Keep it
            # in the rows so the dump gate cannot drop it silently.
            for key, row in missing.items():
                source.setdefault(key, row)
    rows = []
    for key, row in source.items():
        fallback = missing.get(key, {})
        stage = row.get("stage") or fallback.get("stage", "")
        blake3 = row.get("blake3", "")
        byte_count = row.get("bytes", 0)
        line = row.get("line", fallback.get("line", 0))
        container = ""
        exists = False
        if dump_dir is not None and blake3:
            path = dump_dir / f"{blake3}.bin"
            container = str(path)
            exists = path.is_file()
        rows.append(
            {
                "key": key,
                "stage": stage,
                "blake3": blake3,
                "bytes": byte_count,
                "line": line,
                "occurrences": 1,
                "node_mask": 0,
                "flags": 0,
                "inferred": key not in dumps,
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
        "node_masks": {"0/0x0": len(rows)},
        "dumps_present": sum(1 for row in rows if row["dump_present"]),
        "dumps_missing": sum(1 for row in rows if not row["dump_present"]),
        "inferred_keys": sum(1 for row in rows if row["inferred"]),
    }
    for row in rows:
        summary["stages"][row["stage"]] = summary["stages"].get(row["stage"], 0) + 1
    return rows, summary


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


def write_native_pack_manifest(rows: list[dict], path: Path) -> None:
    """Write rows in the shape `native_pack --merge-manifest` parses.

    That builder takes three or four tab columns - container, node_mask, flags
    and an optional expected key - and skips a header labelled
    `container/node_mask/pso_flags`
    (crates/riptide-render/src/bin/native_pack.rs:63, :907-923). The expected
    key makes the merge refuse a row whose translation derives another key.
    """
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        handle.write("container\tnode_mask\tpso_flags\tkey\n")
        for row in rows:
            handle.write(
                f"{row['container']}\t{row['node_mask']}\t0x{row['flags']:x}\t{row['key']}\n"
            )


def main(argv) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--log", required=True, help="loader stderr log")
    parser.add_argument(
        "--dump", help="RIPTIDE_SHADER_DUMP directory (required with --manifest)"
    )
    parser.add_argument("--manifest", help="write the offline pack manifest TSV")
    parser.add_argument("--json", help="write the report JSON")
    parser.add_argument(
        "--placeholder-containers",
        action="store_true",
        help="allow --manifest without --dump and write empty container fields; "
        "historical reproduction only",
    )
    parser.add_argument(
        "--require-dumps",
        action="store_true",
        help="exit 2 when any named container dump is missing",
    )
    parser.add_argument(
        "--graphics",
        action="store_true",
        help="parse the graphics VS/PS misses instead of the compute misses",
    )
    parser.add_argument(
        "--slot67",
        action="store_true",
        help="parse the slot-67 console compute misses "
        "(D3D12-PSO slot67 is not in the pack)",
    )
    args = parser.parse_args(argv)
    if args.graphics and args.slot67:
        parser.error("--graphics and --slot67 are mutually exclusive")
    if args.placeholder_containers:
        if not args.manifest:
            parser.error("--placeholder-containers requires --manifest")
        if args.dump:
            parser.error("--placeholder-containers cannot be combined with --dump")
        if args.require_dumps:
            parser.error("--placeholder-containers cannot be combined with --require-dumps")
    if args.manifest and not args.dump and not args.placeholder_containers:
        print(
            "missing-cs: manifest requires --dump "
            "(or --placeholder-containers for historical reproduction)",
            file=sys.stderr,
        )
        return 2
    log_path = Path(args.log)
    dump_dir = Path(args.dump) if args.dump else None
    if not log_path.is_file():
        print(f"missing-cs: log not found: {log_path}", file=sys.stderr)
        return 2
    if args.graphics:
        rows, summary = build_graphics_manifest(
            log_path,
            dump_dir,
            include_undumped_missing=not args.placeholder_containers,
        )
    elif args.slot67:
        rows, summary = build_slot67_manifest(log_path, dump_dir)
    else:
        rows, summary = build_manifest(log_path, dump_dir)
    print(
        "missing-cs: lines={missing_lines} unique={unique_keys} "
        "dumps={dumps_present}/{dumps_missing} inferred={inferred_keys} "
        "stages={stages} node_masks={node_masks}".format(**summary)
    )
    missing_dumps = summary["dumps_missing"]
    if missing_dumps and not args.placeholder_containers and (
        args.require_dumps or args.manifest
    ):
        print(f"missing-cs: dumps_missing={missing_dumps}", file=sys.stderr)
        return 2
    if args.manifest:
        write = write_native_pack_manifest if args.slot67 else write_manifest
        write(rows, Path(args.manifest))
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
