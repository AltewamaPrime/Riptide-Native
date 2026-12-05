"""Offline CLI test for pe_exports.py."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from pe_test_fixture import run_tool, write_pe_fixture

TOOL = Path(__file__).resolve().with_name("pe_exports.py")


def run_cli(*args: str | Path) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, TOOL, *args],
        capture_output=True,
        text=True,
        timeout=15,
        check=False,
    )


class PeExportsTest(unittest.TestCase):
    def test_selected_ordinals_report_named_exports(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory))
            report = run_tool("pe_exports.py", fixture, "7", "8")

        lines = report.splitlines()
        self.assertIn("name: fixture.dll", lines)
        self.assertIn("ordinal_base: 7 functions: 2 names: 2", lines)
        self.assertEqual(
            [line for line in lines if line.startswith("  #")],
            ["  #7 -> FixtureBeta", "  #8 -> FixtureAlpha"],
        )
        self.assertIn("exported: 2", lines)

    def test_missing_export_directory_is_named(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory), exports=False)
            completed = run_cli(fixture, "7")

        output = completed.stdout + completed.stderr
        self.assertEqual(completed.returncode, 2)
        self.assertEqual(completed.stdout, "")
        self.assertIn(f"no export directory: {fixture}", completed.stderr)
        self.assertNotIn("Traceback", output)

    def test_non_numeric_ordinal_is_named(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory))
            completed = run_cli(fixture, "notanumber")

        output = completed.stdout + completed.stderr
        self.assertEqual(completed.returncode, 2)
        self.assertEqual(completed.stdout, "")
        self.assertIn("invalid ordinal: notanumber", completed.stderr)
        self.assertNotIn("Traceback", output)


if __name__ == "__main__":
    unittest.main()
