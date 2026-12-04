"""Offline CLI test for pe_census.py."""

import tempfile
import unittest
from pathlib import Path

from pe_test_fixture import run_tool, write_ordinal_pe_fixture, write_pe_fixture


class PeCensusTest(unittest.TestCase):
    def test_full_census_reports_static_import_and_named_exports(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory))
            report = run_tool("pe_census.py", fixture, "--full")
            image = fixture.read_bytes()

        header, _, details = report.partition("\n== exports ==\n")
        exports, _, imports = details.partition("\n== full import census ==\n")
        self.assertIn("machine: 0x8664", header.splitlines())
        self.assertIn("imported_dlls: 1; delay_imported_dlls: 0", header.splitlines())
        self.assertEqual(
            exports.rstrip().splitlines(),
            ["  FixtureAlpha rva=0x1104", "  FixtureBeta rva=0x1100"],
        )
        self.assertEqual(
            imports.strip().splitlines(), ["[KERNEL32.dll]", "  GetCurrentProcessId"]
        )
        self.assertIn(b"\0\0GetCurrentProcessId\0", image)

    def test_ordinal_only_import_is_reported_and_counted(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_ordinal_pe_fixture(Path(directory))
            default_report = run_tool("pe_census.py", fixture)
            report = run_tool("pe_census.py", fixture, "--full")
            image = fixture.read_bytes()

        default_header = default_report.split("\n== memory-relevant imports ==\n", 1)[0]
        header, _, details = report.partition("\n== exports ==\n")
        _exports, _, imports = details.partition("\n== full import census ==\n")
        self.assertIn("imported_dlls: 1; delay_imported_dlls: 0", default_header.splitlines())
        self.assertIn("imported_symbols: 1", default_header.splitlines())
        self.assertNotIn(b"GetCurrentProcessId", image)
        self.assertEqual(
            imports.strip().splitlines(), ["[KERNEL32.dll]", "  ordinal:123"]
        )


if __name__ == "__main__":
    unittest.main()
