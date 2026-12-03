"""Self-tests for tools/run-wall.py. Run with python3 tools/run-wall.test.py."""

import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().with_name("run-wall.py")


class RunWallTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)

    def _invoke(self, out, command, *options, wall_timeout="10", timeout=30):
        argv = [
            sys.executable,
            str(TOOL),
            "--timeout",
            wall_timeout,
            "--out",
            str(out),
            *options,
            "--",
            *command,
        ]
        return subprocess.run(argv, capture_output=True, text=True, timeout=timeout)

    def _script(self, code):
        return [sys.executable, "-c", code]

    def _report(self, out):
        return (out / "wall-report.md").read_text(encoding="utf-8")

    def _wall_line(self, report, label):
        lines = [line for line in report.splitlines() if line.startswith(f"- {label}: ")]
        self.assertEqual(len(lines), 1, report)
        return lines[0]

    def test_last_missing_call_names_the_wall(self):
        out = self.root / "missing-call"
        log = (
            "D3D12-DEVICE mode=real feature=12_0\n"
            "MISSING-CALL D3D12!CreatePipelineState from game.exe+0x100 -> E_NOTIMPL\n"
            "MISSING-CALL D3D12!SetPipelineState from game.exe+0x200 -> E_NOTIMPL\n"
            "note: the MISSING-CALL above is not an event\n"
        )
        result = self._invoke(
            out, self._script("import sys; sys.stderr.write(" + repr(log) + ")")
        )

        self.assertEqual(result.returncode, 0, result.stderr)
        report = self._report(out)
        wall = self._wall_line(report, "last MISSING-CALL")
        self.assertIn("D3D12!SetPipelineState", wall)
        self.assertNotIn("CreatePipelineState", wall)
        self.assertIn("verdict: E_NOTIMPL wall", report)

    def test_last_breakpoint(self):
        out = self.root / "breakpoint"
        log = (
            "D3D12-DEVICE mode=real feature=12_0\n"
            "BREAKPOINT rip=0x7ffe00001234 game.exe+0x1234\n"
            "BREAKPOINT rip=0x7ffe00005678 game.exe+0x5678\n"
        )
        result = self._invoke(
            out, self._script("import sys; sys.stderr.write(" + repr(log) + ")")
        )

        self.assertEqual(result.returncode, 0, result.stderr)
        report = self._report(out)
        breakpoint = self._wall_line(report, "last BREAKPOINT")
        self.assertIn("0x7ffe00005678", breakpoint)
        self.assertNotIn("0x7ffe00001234", breakpoint)

    def test_first_device_removed(self):
        out = self.root / "removal"
        log = (
            "D3D12-DEVICE mode=real feature=12_0\n"
            "note: the first DEVICE-REMOVED is not this line\n"
            "DEVICE-REMOVED first=true label=Device.G reason=0x887a0001\n"
            "DEVICE-REMOVED first=false label=Device.H reason=0x887a0001\n"
        )
        result = self._invoke(
            out, self._script("import sys; sys.stderr.write(" + repr(log) + ")")
        )

        self.assertEqual(result.returncode, 0, result.stderr)
        report = self._report(out)
        removal = self._wall_line(report, "first DEVICE-REMOVED")
        self.assertIn("label=Device.G", removal)
        self.assertNotIn("label=Device.H", removal)

    def test_counters_and_separate_streams(self):
        out = self.root / "counters"
        cwd = self.root / "work"
        cwd.mkdir()
        stdout = (
            "Game State: Game Init, Frame 0\n"
            "SetPipelineState=57\n"
            "SetPipelineState=58\n"
        )
        stderr = (
            "D3D12-PRESENT image 3\n"
            "counters pso=102 removed=1 presents=9 draws=245 translated=12 "
            "native_refused=2\n"
            "later counters pso=102 removed=0 presents=9 draws=245 translated=12 "
            "native_refused=2\n"
        )
        code = (
            "import sys; "
            "sys.stdout.write(" + repr(stdout) + "); sys.stdout.flush(); "
            "sys.stderr.write(" + repr(stderr) + "); "
            "sys.exit(3)"
        )
        result = self._invoke(out, self._script(code), "--cwd", str(cwd))

        self.assertEqual(result.returncode, 3, result.stderr)
        report = self._report(out)
        for counter in (
            "- pso=102",
            "- removed=1",
            "- presents=9",
            "- draws=245",
            "- translated=12",
            "- native_refused=2",
            "- SetPipelineState=58",
        ):
            self.assertIn(counter, report)
        self.assertIn(
            "- Game State: 1 line(s), last: Game State: Game Init, Frame 0", report
        )
        self.assertIn("- D3D12-PRESENT image: 1 line(s), last: D3D12-PRESENT image 3", report)
        self.assertIn("- result: exit 3", report)
        self.assertIn(f"- cwd: `{cwd.resolve()}`", report)

        self.assertEqual(
            (out / "stdout.log").read_text(encoding="utf-8").splitlines(),
            stdout.splitlines(),
        )
        self.assertEqual(
            (out / "stderr.log").read_text(encoding="utf-8").splitlines(),
            stderr.splitlines(),
        )
        combined = (out / "combined.log").read_text(encoding="utf-8").splitlines()
        for line in stdout.splitlines() + stderr.splitlines():
            self.assertIn(line, combined)

    def test_timeout_kills_and_is_reported(self):
        out = self.root / "timeout"
        started = time.monotonic()
        result = self._invoke(
            out, self._script("import time; time.sleep(30)"), wall_timeout="0.5"
        )
        elapsed = time.monotonic() - started

        self.assertEqual(result.returncode, 124, result.stderr)
        self.assertLess(elapsed, 10)
        report = self._report(out)
        self.assertIn("- result: timed out after 0.5s (killed)", report)

    def test_missing_executable_fails_by_name(self):
        out = self.root / "missing-executable"
        name = "riptide-no-such-command-9c1f"
        result = self._invoke(out, [name])

        self.assertEqual(result.returncode, 127, result.stderr)
        self.assertIn(name, result.stderr)
        report = self._report(out)
        self.assertIn(f"executable not found: {name}", report)

    def test_empty_log_is_not_an_error(self):
        out = self.root / "empty"
        cwd = self.root / "empty-cwd"
        cwd.mkdir()
        result = self._invoke(out, self._script("pass"), "--cwd", str(cwd))

        self.assertEqual(result.returncode, 0, result.stderr)
        report = self._report(out)
        self.assertIn("- log: empty", report)
        self.assertIn("- pso=absent", report)
        self.assertIn("- last MISSING-CALL: absent", report)
        self.assertIn("- last BREAKPOINT: absent", report)
        self.assertIn("- first DEVICE-REMOVED: absent", report)
        self.assertIn("verdict: unknown", report)
        self.assertIn(f"- cwd: `{cwd.resolve()}`", report)


if __name__ == "__main__":
    unittest.main()
