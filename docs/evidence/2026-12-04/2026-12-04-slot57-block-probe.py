#!/usr/bin/env python3
"""Check whether the slot-57 pair0 block matches a parser we have.

The 388-byte pair0 from run 161 was dumped outside the repository; only the
first 48 bytes were copied into the evidence note.  This probe pins those 48
bytes, attempts the reference subobject stream and PM4 walks, and disassembles
the prefix with capstone.  It does not invent a field layout: if no parser
matches, it prints `fields: none` and exits 0.

Usage:
    python docs/evidence/2026-12-04/2026-12-04-slot57-block-probe.py
    python docs/evidence/2026-12-04/2026-12-04-slot57-block-probe.py --pair0 pair0.bin

The optional file is only the bytes the title gave us; it is not read from the
repository, and no game data is opened.
"""

from __future__ import annotations

import argparse
import struct
import sys
from pathlib import Path

# The only pinned bytes of pair0 that survive in the repository:
# docs/evidence/2026-12-03/2026-12-03-native-pso57-description.md lines 37-39.
PINNED = bytes.fromhex(
    "08 d8 05 40 04 00 00 00 60 00 10 00 42 00 02 00"
    "a0 16 05 b5 00 00 00 00 00 00 00 00 00 00 00 00"
    "00 00 00 00 00 00 00 00 1c 01 4c 00 02 00 00 00"
)

# victory-gpu/src/pipeline.rs:721-743: the reference's stream subobject kinds.
REFERENCE_KINDS = {
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20,
    21, 22, 23, 24,
}
# victory-gpu/src/pipeline.rs:917-951: the stream's fixed layout test.
REFERENCE_FIXED = {
    0x10: 24,  # header/root
    0x28: 2,   # pixel shader
    0x40: 3,
    0x58: 4,
    0x70: 5,
    0x88: 8,
}


def words(data: bytes) -> list[int]:
    usable = len(data) - (len(data) % 4)
    return list(struct.unpack("<%dI" % (usable // 4), data[:usable]))


def words_hex(data: bytes) -> str:
    return " ".join(f"{b:02x}" for b in data)


def reference_stream(data: bytes) -> tuple[bool, str]:
    """Walk the reference's sequential kind/size stream (pipeline.rs:765-775)."""
    at = 0
    while at + 8 <= len(data):
        kind = struct.unpack_from("<I", data, at)[0]
        if kind not in REFERENCE_KINDS:
            return False, f"unknown kind {kind:#010x} at 0x{at:x}; the reference stops"
        # The size table is in pipeline.rs:721-743; only `kind` matters for the
        # first-word match, and a full stream is out of scope here.
        return False, f"kind {kind:#x} at 0x{at:x} is known; no full-stream fixture"
    return False, f"only {len(data)} bytes; no complete subobject at 0x0"


def reference_fixed(data: bytes) -> tuple[bool, str]:
    """Check the reference's fixed-offset stream layout (pipeline.rs:917-951)."""
    checked = 0
    for at, expected in REFERENCE_FIXED.items():
        if at + 4 > len(data):
            continue
        checked += 1
        got = struct.unpack_from("<I", data, at)[0]
        if got != expected:
            return False, f"0x{at:02x}: {got:#010x} != expected kind {expected}"
    if checked == 0:
        return False, "prefix has no fixed-layout word"
    return True, f"fixed layout matches at {checked} checked offset(s)"


def pm4_walk(data: bytes) -> tuple[bool, list[str]]:
    """Walk PM4 type 0/1/2/3 packets over the available bytes."""
    ws = words(data)
    at = 0
    rows: list[str] = []
    while at < len(ws):
        h = ws[at]
        typ = h >> 30
        if typ == 3:
            count = (h >> 16) & 0x3FFF
            op = (h >> 8) & 0xFF
            rows.append(f"0x{at * 4:03x}: type3 op={op:#x} count={count}")
            at += 1 + count
        elif typ == 0:
            count = (h >> 16) & 0x3FFF
            reg = h & 0xFFFF
            values = ws[at + 1 : at + 2 + count]
            if len(values) < count + 1:
                rows.append(
                    f"0x{at * 4:03x}: type0 reg={reg:#06x} count={count} "
                    f"(needs {count + 1} value(s), has {len(values)})"
                )
                return False, rows
            rows.append(
                f"0x{at * 4:03x}: type0 reg={reg:#06x} count={count} "
                + " ".join(f"{v:#010x}" for v in values)
            )
            at += 2 + count
        elif typ == 1:
            rows.append(f"0x{at * 4:03x}: type1 reg={h & 0xFFFF:#06x} value={h >> 16:#06x}")
            at += 1
        else:
            rows.append(f"0x{at * 4:03x}: type2 payload={h & 0x3FFFFFFF:#x}")
            at += 1
    return True, rows


def capstone_rows(data: bytes) -> list[str]:
    try:
        from capstone import CS_ARCH_ARM64, CS_ARCH_X86, CS_MODE_64, CS_MODE_ARM, Cs
    except ImportError:
        return ["capstone: unavailable"]
    rows: list[str] = []
    for arch, mode, name in (
        (CS_ARCH_X86, CS_MODE_64, "x86-64"),
        (CS_ARCH_ARM64, CS_MODE_ARM, "aarch64"),
    ):
        md = Cs(arch, mode)
        decoded = list(md.disasm(data, 0))
        rows.append(f"capstone {name}: {len(decoded)} instruction(s)")
        for insn in decoded[:6]:
            rows.append(f"  {insn.address:04x}: {insn.mnemonic} {insn.op_str}")
        if len(decoded) > 6:
            rows.append(f"  ... {len(decoded) - 6} more")
    return rows


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument(
        "--pair0",
        type=Path,
        help="optional full pair0.bin; defaults to the pinned 48-byte prefix",
    )
    args = parser.parse_args(argv)

    if args.pair0:
        try:
            data = args.pair0.read_bytes()
        except OSError as exc:
            print(f"pair0: cannot read {args.pair0}: {exc}")
            return 2
        provenance = f"{args.pair0} ({len(data)} bytes)"
    else:
        data = PINNED
        provenance = f"pinned 48-byte prefix of the 388-byte run-161 pair0"

    print(f"pair0: {provenance}")
    print(f"first words: {words_hex(data[:48])}")
    print(f"length: {len(data)} bytes; first word: 0x{words(data)[0]:08x}")

    matched = False
    ok, detail = reference_stream(data)
    print(f"reference sequential stream: {'match' if ok else 'no-match'} ({detail})")
    matched |= ok

    ok, detail = reference_fixed(data)
    print(f"reference fixed layout: {'match' if ok else 'no-match'} ({detail})")
    matched |= ok

    complete, rows = pm4_walk(data)
    print(f"pm4 walk: {'complete' if complete else 'truncated'}")
    for row in rows:
        print(f"  {row}")
    if rows and "type0" in rows[-1] and not complete:
        print("pm4: the prefix ends inside a type-0 packet; the full 388 bytes are needed")

    for row in capstone_rows(data[:48]):
        print(row)

    if matched:
        print("verdict: match; a field table may be possible (not produced here)")
        return 0
    print("verdict: no-match; no parser produced a field table")
    print("fields: none (no defaults)")
    return 0


if __name__ == "__main__":
    sys.exit(main())
