"""Offline CLI test for slot-scan.py."""

import tempfile
import unittest
from pathlib import Path

from pe_test_fixture import run_tool, write_pe_fixture


class SlotScanTest(unittest.TestCase):
    def test_counts_the_selected_console_slot_and_names_the_caller(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory))
            report = run_tool("slot-scan.py", "--exe", fixture, "--slot", "0x1c8", "--top", "5")

        self.assertIn("functions: 1; text: 0.0 MB", report)
        self.assertIn("      1  [0x1c8]", report)
        self.assertIn(
            "  [0x1c8]     1 static sites  callers=['0x200b']",
            report,
        )

    def test_a_slot_with_no_sites_reports_zero(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory))
            report = run_tool("slot-scan.py", "--exe", fixture, "--slot", "0x2b0", "--top", "5")

        self.assertIn("  [0x2b0]     0 static sites  callers=[]", report)


if __name__ == "__main__":
    unittest.main()
