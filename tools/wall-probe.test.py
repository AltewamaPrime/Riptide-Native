"""Offline CLI test for wall-probe.py."""

import tempfile
import unittest
from pathlib import Path

from pe_test_fixture import run_tool, write_pe_fixture


class WallProbeTest(unittest.TestCase):
    def test_reports_covered_import_and_static_call_sites(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = root / "hle"
            hle.mkdir()
            (hle / "title.rs").write_text(
                'dlls: &["KERNEL32.dll"]\nHleExport { name: "GetCurrentProcessId" }\n',
                encoding="utf-8",
            )
            report = run_tool("wall-probe.py", "--exe", fixture, "--hle", hle, "--top", "5")

        self.assertIn("imports: 1 symbols, 1 DLLs; console DLLs: 1", report)
        self.assertIn("== uncovered console imports: 0 ==", report)
        self.assertIn("     1  ours    KERNEL32.dll!GetCurrentProcessId", report)

    def test_boot_reachability_follows_the_direct_call_to_the_thunk(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = root / "hle"
            hle.mkdir()
            (hle / "title.rs").write_text(
                'dlls: &["KERNEL32.dll"]\nHleExport { name: "GetCurrentProcessId" }\n',
                encoding="utf-8",
            )
            report = run_tool(
                "wall-probe.py", "--exe", fixture, "--hle", hle, "--boot", "--top", "5"
            )

        self.assertIn("functions in .pdata: 1; reachable within 8 hops: 1", report)
        self.assertIn("1 reachable callers  KERNEL32.dll!GetCurrentProcessId", report)


if __name__ == "__main__":
    unittest.main()
