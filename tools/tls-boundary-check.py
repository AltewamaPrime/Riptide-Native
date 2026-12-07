#!/usr/bin/env python3
"""Prove the x64 TLS load pattern only matches instruction starts.

Usage:
    python3 tools/tls-boundary-check.py --binary <user-supplied.exe>
        [--objdump <command>] [--objdump-arg <arg>] ...

The binary stays outside this repository. The checker scans the exact
`65 REX 8B ModRM 25 58 00 00 00` pattern in `.text`, then streams
`objdump -d -j .text --no-show-raw-insn` and requires every hit address to be
the address of a decoded instruction. Exit 0 only when all hits are starts.
The disassembler is `objdump` from `PATH` unless `--objdump` gives another
command; repeat `--objdump-arg` for each of its arguments.
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
from pathlib import Path

SECTION_RE = re.compile(r"^\s*\d+\s+\.text\s+([0-9a-fA-F]+)\s+([0-9a-fA-F]+)\s+\S+\s+([0-9a-fA-F]+)")
ADDRESS_RE = re.compile(r"^\s*([0-9a-fA-F]+):")


def text_range(binary: Path, objdump: list[str]) -> tuple[int, int]:
    out = subprocess.run(
        [*objdump, "-h", str(binary)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    for line in out.splitlines():
        match = SECTION_RE.match(line)
        if match:
            size, vma, offset = (int(value, 16) for value in match.groups())
            return vma, offset + size
    raise ValueError("objdump did not report a .text section")


def scan_hits(data: bytes, base: int) -> list[int]:
    hits = []
    offset = 0
    while offset + 9 <= len(data):
        code = data[offset : offset + 9]
        rex = code[1]
        if (
            code[0] == 0x65
            and rex in (0x48, 0x4C)
            and code[2] == 0x8B
            and code[3] & 0xC7 == 0x04
            and code[4:] == b"%\x58\x00\x00\x00"
        ):
            register = ((code[3] >> 3) & 7) | (8 if rex & 4 else 0)
            if register != 4:
                hits.append(base + offset)
                offset += 9
                continue
        offset += 1
    return hits


def check(binary: Path, objdump: list[str]) -> int:
    data = binary.read_bytes()
    vma, end = text_range(binary, objdump)
    # objdump's section end is a file offset only when the section is last;
    # derive the byte count from the matching .text size instead.
    out = subprocess.run(
        [*objdump, "-h", str(binary)],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    size = None
    for line in out.splitlines():
        match = SECTION_RE.match(line)
        if match:
            size = int(match.group(1), 16)
            break
    if size is None:
        raise ValueError("objdump did not report a .text size")
    # The .text file offset is the 6th header field; re-read it explicitly.
    header = next(line for line in out.splitlines() if SECTION_RE.match(line))
    fields = header.split()
    file_offset = int(fields[5], 16)
    hits = scan_hits(data[file_offset : file_offset + size], vma)
    if not hits:
        raise ValueError("no TLS load pattern hits found")
    print(f"hits={len(hits)} text=0x{size:x} vma=0x{vma:x}")

    address_re = ADDRESS_RE
    index = 0
    instructions = 0
    process = subprocess.Popen(
        [*objdump, "-d", "-j", ".text", "--no-show-raw-insn", str(binary)],
        stdout=subprocess.PIPE,
        stderr=subprocess.PIPE,
        text=True,
        bufsize=1,
    )
    assert process.stdout is not None
    for line in process.stdout:
        match = address_re.match(line)
        if not match:
            continue
        address = int(match.group(1), 16)
        instructions += 1
        while index < len(hits) and address > hits[index]:
            print(f"FAIL hit 0x{hits[index]:x} is not an instruction start", file=sys.stderr)
            process.terminate()
            return 1
        while index < len(hits) and address == hits[index]:
            index += 1
    if index != len(hits):
        print(f"FAIL {len(hits) - index} hits not decoded", file=sys.stderr)
        return 1
    print(f"OK all {len(hits)} hits are instruction starts; instructions={instructions}")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--binary", required=True, type=Path)
    parser.add_argument(
        "--objdump",
        default="objdump",
        metavar="CMD",
        help="disassembler command (default: objdump)",
    )
    parser.add_argument(
        "--objdump-arg",
        action="append",
        default=[],
        metavar="ARG",
        help="argument for --objdump; repeat as needed; use --objdump-arg=-c "
        "for values starting with '-'",
    )
    args = parser.parse_args()
    try:
        return check(args.binary, [args.objdump, *args.objdump_arg])
    except (OSError, ValueError, subprocess.CalledProcessError) as exc:
        print(f"tls-boundary-check: {exc}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    raise SystemExit(main())
