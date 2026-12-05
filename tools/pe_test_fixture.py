"""Build a data-only PE32+ DLL with a code section for offline CLI tests."""

import subprocess
import sys
from pathlib import Path
from struct import pack_into


ORDINAL_IMPORT = 123


def write_pe_fixture(
    directory: Path,
    exports: bool = True,
    ordinal: int | None = None,
    direct_iat: bool = False,
    delay: bool = False,
    delay_dll: str = "xmem.dll",
    delay_symbol: str = "XMemAlloc",
) -> Path:
    """Write two export names, one import, and a small .text/.pdata pair.

    With exports=False the export directory entry is left zeroed, so the image
    has no export table; every other byte stays the same. With ordinal=N
    (1 <= N <= 0xFFFF) the single thunk is an import-by-ordinal entry instead of
    the named import; the layout is unchanged. With direct_iat=True the code
    makes RIP-relative calls through the IAT and through an address outside it
    instead of using a jmp thunk. With delay=True the image also carries a
    delay-import directory for delay_dll!delay_symbol, xmem.dll!XMemAlloc by
    default; the static import is unchanged.
    """
    file_alignment = 0x200
    section_rva = 0x1000
    text_rva = 0x2000
    pe_offset = 0x80
    optional_header_size = 0xF0
    image = bytearray(4 * file_alignment)

    # DOS header and PE signature/COFF header (AMD64, fixed-base DLL).
    pack_into(
        "<2s13H", image, 0,
        b"MZ", 0, 2, 0, 4, 0, 0xFFFF, 0, 0xB8, 0, 0, 0, 0x40, 0,
    )
    pack_into("<I", image, 0x3C, pe_offset)
    pack_into(
        "<4sHHIIIHH", image, pe_offset,
        b"PE\0\0", 0x8664, 3, 0, 0, 0, optional_header_size, 0x2023,
    )

    optional = pe_offset + 24
    pack_into(
        "<HBBIIIII", image, optional,
        0x20B, 0, 0, 0x200, 0x400, 0, text_rva, text_rva,
    )
    pack_into(
        "<QII6H4I2H4Q2I", image, optional + 24,
        0x180000000, section_rva, file_alignment,  # Image base and alignments
        6, 0, 0, 0, 6, 0,  # OS, image and subsystem versions
        0, 0x4000, file_alignment, 0,  # Image and header sizes
        3, 0x0100,  # Console subsystem, NX compatible
        0x100000, 0x1000, 0x100000, 0x1000, 0, 16,  # Stack, heap, directory count
    )
    directories = optional + 112
    pack_into("<IIII", image, directories, section_rva, 0x70, section_rva + 0x80, 40)
    if not exports:
        pack_into("<II", image, directories, 0, 0)
    pack_into("<II", image, directories + 12 * 8, section_rva + 0xC0, 16)  # IAT
    if delay:
        # One descriptor plus the zero terminator, then the DLL name, INT, IAT,
        # hint/name and module-handle slot.
        pack_into("<II", image, directories + 13 * 8, section_rva + 0x120, 64)

    def section(index, name, virtual_size, virtual_address, characteristics):
        pack_into(
            "<8s6I2HI", image, optional + optional_header_size + index * 40,
            name, virtual_size, virtual_address, file_alignment,
            (index + 1) * file_alignment,
            0, 0, 0, 0, characteristics,
        )

    section(0, b".rdata", 0x1A8 if delay else 0x108, section_rva, 0x40000040)
    section(1, b".text", file_alignment, text_rva, 0x60000020)
    section(2, b".pdata", file_alignment, text_rva + section_rva, 0x40000040)

    data = memoryview(image)[file_alignment:2 * file_alignment]

    def rva(offset: int) -> int:
        return section_rva + offset

    def put(offset: int, value: bytes) -> None:
        data[offset:offset + len(value)] = value

    # Export names are sorted. Their indices into the address table are not.
    pack_into(
        "<IIHH7I", data, 0, 0, 0, 0, 0,
        rva(0x40), 7, 2, 2, rva(0x28), rva(0x30), rva(0x38),
    )
    pack_into("<4I2H", data, 0x28, rva(0x100), rva(0x104), rva(0x50), rva(0x60), 1, 0)
    put(0x40, b"fixture.dll\0")
    put(0x50, b"FixtureAlpha\0")
    put(0x60, b"FixtureBeta\0")
    pack_into("<II", data, 0x100, 1, 2)

    if delay:
        try:
            dll_bytes = delay_dll.encode("ascii") + b"\0"
            symbol_bytes = delay_symbol.encode("ascii") + b"\0"
        except UnicodeEncodeError as exc:
            raise ValueError("delay names must be ASCII") from exc
        if len(dll_bytes) > 0x10 or len(symbol_bytes) + 2 > 0x10:
            raise ValueError("delay names exceed the fixture slots")

        # ImgDelayDescr with RVA attributes, followed at 0x140 by the zero
        # descriptor that ends the directory.
        pack_into(
            "<8I", data, 0x120,
            1, rva(0x160), rva(0x1A0), rva(0x180), rva(0x170), 0, 0, 0,
        )
        put(0x160, dll_bytes)
        pack_into("<2Q", data, 0x170, rva(0x190), 0)  # Delay INT
        pack_into("<2Q", data, 0x180, rva(0x190), 0)  # Delay IAT
        put(0x190, b"\0\0" + symbol_bytes)

    # One import descriptor, plus the zero terminator and two terminated thunk tables.
    pack_into("<5I", data, 0x80, rva(0xB0), 0, 0, rva(0xD0), rva(0xC0))
    if ordinal is None:
        pack_into("<Q", data, 0xB0, rva(0xE0))
        pack_into("<Q", data, 0xC0, rva(0xE0))
        put(0xE0, b"\0\0GetCurrentProcessId\0")
    else:
        thunk = 0x8000000000000000 | ordinal
        pack_into("<Q", data, 0xB0, thunk)
        pack_into("<Q", data, 0xC0, thunk)
    put(0xD0, b"KERNEL32.dll\0")

    text = bytearray(file_alignment)
    if direct_iat:
        # .text: a RIP-relative call outside the IAT (ignored), a direct
        # `ff 15` call through the IAT (counted once), and a return.
        pack_into("<Hi", text, 0, 0x15FF, rva(0x80) - (text_rva + 6))
        pack_into("<Hi", text, 6, 0x15FF, rva(0xC0) - (text_rva + 12))
        text[0xC] = 0xC3
    else:
        # .text: an IAT thunk, a direct call to it, a console-slot call, and the
        # x64 TLS load pattern (`65 48 8B 04 25 58 00 00 00`).
        pack_into("<Hi", text, 0, 0x25FF, rva(0xC0) - (text_rva + 6))
        pack_into("<Bi", text, 6, 0xE8, text_rva - (text_rva + 11))
        pack_into("<HI", text, 0xB, 0x90FF, 0x1C8)
        text[0x11:0x1A] = b"\x65\x48\x8B\x04\x25\x58\x00\x00\x00"
        text[0x1A] = 0xC3
    image[2 * file_alignment:3 * file_alignment] = text

    # One RUNTIME_FUNCTION covering the whole synthetic program.
    unwind = bytearray(file_alignment)
    pack_into("<III", unwind, 0, text_rva, text_rva + 0x20, 0)
    image[3 * file_alignment:4 * file_alignment] = unwind

    path = directory / "fixture.dll"
    path.write_bytes(image)
    return path


def write_ordinal_pe_fixture(directory: Path) -> Path:
    """Write the same image with one import-by-ordinal IAT entry."""
    return write_pe_fixture(directory, ordinal=ORDINAL_IMPORT)


def write_direct_iat_pe_fixture(directory: Path) -> Path:
    """Write the same image with direct RIP-relative IAT calls instead of a thunk."""
    return write_pe_fixture(directory, direct_iat=True)


def write_delay_pe_fixture(
    directory: Path,
    dll: str = "xmem.dll",
    symbol: str = "XMemAlloc",
) -> Path:
    """Write the same image with one delay-imported DLL!symbol."""
    return write_pe_fixture(directory, delay=True, delay_dll=dll, delay_symbol=symbol)


def run_tool(script: str, *args: str | Path) -> str:
    """Run a Python metadata tool, never the PE fixture."""
    tool = Path(__file__).resolve().with_name(script)
    return subprocess.check_output([sys.executable, tool, *args], text=True, timeout=15)
