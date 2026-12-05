"""Offline CLI test for tls-boundary-check.py with a fake objdump."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

from pe_test_fixture import write_pe_fixture

TOOL = Path(__file__).resolve().with_name("tls-boundary-check.py")

TEXT_HEADER = (
    "  1 .text        00000200  0000000000002000  0000000000002000"
    "  0000000000000400  2**4\n"
)
DATA_HEADER = (
    "  0 .data        00000010  0000000000003000  0000000000003000"
    "  0000000000000500  2**2\n"
)


def write_fake_objdump(directory: Path, header: str, disassembly: str) -> Path:
    script = directory / "fake_objdump.py"
    script.write_text(
        "import sys\n"
        "if '-h' in sys.argv:\n"
        f"    sys.stdout.write({header!r})\n"
        "elif '-d' in sys.argv:\n"
        f"    sys.stdout.write({disassembly!r})\n",
        encoding="utf-8",
    )
    return script


def run_check(binary: Path, header: str, disassembly: str) -> subprocess.CompletedProcess:
    with tempfile.TemporaryDirectory() as directory:
        script = write_fake_objdump(Path(directory), header, disassembly)
        return subprocess.run(
            [
                sys.executable,
                TOOL,
                "--binary",
                str(binary),
                "--objdump",
                sys.executable,
                "--objdump-arg",
                str(script),
            ],
            capture_output=True,
            text=True,
        )


class TlsBoundaryCheckTest(unittest.TestCase):
    def test_hits_that_start_instructions_pass(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory))
            result = run_check(
                fixture,
                TEXT_HEADER,
                "  2011:\tmov %gs:0x58,%rax\n  201a:\tret\n",
            )

        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn("OK all 1 hits are instruction starts", result.stdout)

    def test_a_hit_mid_instruction_fails(self):
        with tempfile.TemporaryDirectory() as directory:
            fixture = write_pe_fixture(Path(directory))
            result = run_check(fixture, TEXT_HEADER, "  2012:\tnop\n")

        self.assertEqual(result.returncode, 1, result.stderr)
        self.assertIn("FAIL hit 0x2011 is not an instruction start", result.stderr)

    def test_a_text_without_the_pattern_names_the_no_hit_error(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plain = root / "plain.bin"
            plain.write_bytes(bytes(0x200))
            result = run_check(plain, TEXT_HEADER, "")

        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn("no TLS load pattern hits found", result.stderr)

    def test_a_binary_without_text_names_the_missing_section(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            plain = root / "plain.bin"
            plain.write_bytes(bytes(0x200))
            result = run_check(plain, DATA_HEADER, "")

        self.assertEqual(result.returncode, 2, result.stderr)
        self.assertIn("objdump did not report a .text section", result.stderr)


if __name__ == "__main__":
    unittest.main()
