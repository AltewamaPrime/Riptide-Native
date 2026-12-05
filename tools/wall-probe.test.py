"""Offline CLI test for wall-probe.py."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from pe_test_fixture import (
    run_tool,
    write_direct_iat_pe_fixture,
    write_ordinal_pe_fixture,
    write_pe_fixture,
)

TOOL = Path(__file__).resolve().with_name("wall-probe.py")


class WallProbeTest(unittest.TestCase):
    def _run(self, *args):
        return subprocess.run(
            [sys.executable, TOOL, *args], capture_output=True, text=True, timeout=15
        )

    def _write_hle(self, root):
        hle = root / "hle"
        hle.mkdir()
        (hle / "title.rs").write_text(
            'dlls: &["KERNEL32.dll"]\nHleExport { name: "GetCurrentProcessId" }\n',
            encoding="utf-8",
        )
        return hle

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

    def test_direct_iat_call_is_counted_once_and_non_iat_call_is_ignored(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_direct_iat_pe_fixture(root)
            hle = self._write_hle(root)
            report = run_tool("wall-probe.py", "--exe", fixture, "--hle", hle, "--top", "5")

        self.assertIn("imports: 1 symbols, 1 DLLs; console DLLs: 1", report)
        self.assertIn("== uncovered console imports: 0 ==", report)
        self.assertIn("     1  ours    KERNEL32.dll!GetCurrentProcessId", report)

    def test_ordinal_only_import_is_reported_in_the_census_and_uncovered_list(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_ordinal_pe_fixture(root)
            hle = self._write_hle(root)
            report = run_tool("wall-probe.py", "--exe", fixture, "--hle", hle, "--top", "5")

        self.assertIn("imports: 1 symbols, 1 DLLs; console DLLs: 1", report)
        self.assertIn("== uncovered console imports: 1 ==", report)
        self.assertIn("  KERNEL32.dll!ordinal:123 iat_rva=0x10c0", report)
        self.assertIn("       1  MISSING KERNEL32.dll!ordinal:123", report)
        self.assertNotIn("GetCurrentProcessId", report)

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

    def test_missing_reference_directory_exits_2_with_named_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = self._write_hle(root)
            missing = root / "missing"
            result = self._run("--exe", fixture, "--hle", hle, "--ref", missing)

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("reference directory not found", result.stderr)
        self.assertIn(str(missing), result.stderr)
        self.assertEqual(result.stdout, "")

    def test_empty_reference_argument_exits_2_with_named_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = self._write_hle(root)
            result = self._run("--exe", fixture, "--hle", hle, "--ref", "")

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("reference directory not found", result.stderr)
        self.assertEqual(result.stdout, "")

    def test_valid_reference_directory_reports_reference_exports(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = self._write_hle(root)
            ref = root / "ref"
            ref.mkdir()
            (ref / "process.rs").write_text(
                'dlls: &["KERNEL32.dll"]\nhle_export!(FixtureAlpha)\n',
                encoding="utf-8",
            )
            result = self._run("--exe", fixture, "--hle", hle, "--ref", ref, "--top", "5")

        self.assertEqual(result.returncode, 0, (result.stdout, result.stderr))
        self.assertIn("reference exports: 1", result.stdout)
        self.assertIn(
            "== reference export names present as title strings, not in HLE: 1 ==",
            result.stdout,
        )
        self.assertIn("FixtureAlpha", result.stdout)

    def test_empty_reference_directory_exits_2_with_named_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = self._write_hle(root)
            ref = root / "ref"
            ref.mkdir()
            result = self._run("--exe", fixture, "--hle", hle, "--ref", ref)

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("no reference modules found", result.stderr)
        self.assertIn(str(ref), result.stderr)
        self.assertEqual(result.stdout, "")


if __name__ == "__main__":
    unittest.main()
