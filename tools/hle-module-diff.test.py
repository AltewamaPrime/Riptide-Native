"""Offline CLI test for hle-module-diff.py."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from pe_test_fixture import run_tool, write_pe_fixture

TOOL = Path(__file__).resolve().with_name("hle-module-diff.py")


class HleModuleDiffTest(unittest.TestCase):
    def _run(self, *args):
        return subprocess.run(
            [sys.executable, TOOL, *args], capture_output=True, text=True, timeout=15
        )

    def _write_hle(self, root):
        hle = root / "hle"
        hle.mkdir()
        (hle / "ours.rs").write_text(
            'dlls: &["other.dll"]\nHleExport { name: "FixtureAlpha" }\n',
            encoding="utf-8",
        )
        return hle

    def test_reports_unserved_dll_with_import_and_missing_export_counts(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = root / "hle"
            ref = root / "ref"
            hle.mkdir()
            ref.mkdir()
            (hle / "ours.rs").write_text(
                'dlls: &["other.dll"]\nHleExport { name: "FixtureAlpha" }\n',
                encoding="utf-8",
            )
            (ref / "process.rs").write_text(
                'dlls: &["kernel32.dll"]\nhle_export!(FixtureAlpha)\nhle_export!(FixtureBeta)\n',
                encoding="utf-8",
            )
            report = run_tool("hle-module-diff.py", "--hle", hle, "--ref", ref, "--exe", fixture)

        _, _, details = report.partition("\n== reference modules with no DLL served by our HLE ==\n")
        unserved, _, _ = details.partition("\n== reference exports damped")
        lines = [" ".join(line.split()) for line in unserved.splitlines() if line.strip()]
        self.assertEqual(
            lines,
            [
                "process.rs imports= 1 exports missing= 1/ 2 dlls=kernel32.dll",
                "static imports behind unserved reference families: 1",
            ],
        )

    def test_missing_reference_directory_exits_2_with_named_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = self._write_hle(root)
            missing = root / "missing"
            result = self._run("--hle", hle, "--ref", missing, "--exe", fixture)

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("reference directory not found", result.stderr)
        self.assertIn(str(missing), result.stderr)
        self.assertEqual(result.stdout, "")

    def test_empty_reference_directory_exits_2_with_named_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = self._write_hle(root)
            ref = root / "ref"
            ref.mkdir()
            result = self._run("--hle", hle, "--ref", ref, "--exe", fixture)

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("no reference modules found", result.stderr)
        self.assertIn(str(ref), result.stderr)
        self.assertEqual(result.stdout, "")

    def test_missing_reference_is_named_before_a_missing_hle(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            missing_ref = root / "missing-ref"
            missing_hle = root / "missing-hle"
            result = self._run("--hle", missing_hle, "--ref", missing_ref, "--exe", fixture)

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("reference directory not found", result.stderr)
        self.assertIn(str(missing_ref), result.stderr)
        self.assertNotIn("HLE directory not found", result.stderr)
        self.assertEqual(result.stdout, "")

    def test_missing_hle_directory_exits_2_with_named_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            ref = root / "ref"
            ref.mkdir()
            (ref / "process.rs").write_text('dlls: &["kernel32.dll"]\n', encoding="utf-8")
            missing = root / "missing-hle"
            result = self._run("--hle", missing, "--ref", ref, "--exe", fixture)

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("HLE directory not found", result.stderr)
        self.assertIn(str(missing), result.stderr)
        self.assertEqual(result.stdout, "")

    def test_empty_hle_directory_exits_2_with_named_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            fixture = write_pe_fixture(root)
            hle = root / "hle"
            hle.mkdir()
            ref = root / "ref"
            ref.mkdir()
            (ref / "process.rs").write_text('dlls: &["kernel32.dll"]\n', encoding="utf-8")
            result = self._run("--hle", hle, "--ref", ref, "--exe", fixture)

        self.assertEqual(result.returncode, 2, (result.stdout, result.stderr))
        self.assertIn("no HLE modules found", result.stderr)
        self.assertIn(str(hle), result.stderr)
        self.assertEqual(result.stdout, "")


if __name__ == "__main__":
    unittest.main()
