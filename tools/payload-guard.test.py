"""Self-tests for tools/payload-guard.py. Run with python tools/payload-guard.test.py."""

import importlib.util
import os
import re
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

_TOOLS_DIR = Path(__file__).resolve().parent
_MODULE_PATH = _TOOLS_DIR / "payload-guard.py"
_spec = importlib.util.spec_from_file_location("payload_guard", _MODULE_PATH)
_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mod)

GAME_PAYLOAD_EXTENSIONS = _mod.GAME_PAYLOAD_EXTENSIONS
MAX_BYTES = _mod.MAX_BYTES
check_paths = _mod.check_paths

REQUIRED_GAME_PAYLOAD_EXTENSIONS = frozenset(
    {
        ".bin",
        ".hsh",
        ".xvd",
        ".xex",
        ".xvc",
        ".rpf",
        ".pak",
        ".pak2",
        ".sga",
        ".wad",
        ".bik",
        ".bk2",
        ".dll",
        ".pdb",
        ".fingerprint",
    }
)
REQUIRED_MAX_BYTES = 5_000_000

PNG_1X1 = bytes.fromhex(
    "89504e470d0a1a0a0000000d49484452000000010000000108060000001f15c4"
    "890000000d49444154789c6360000000020001e221bc330000000049454e44ae"
    "426082"
)


def _tmpdir():
    """Return a TemporaryDirectory whose base lives under TMPDIR or the repo target."""
    base = os.environ.get("TMPDIR")
    if not base:
        base = Path(__file__).resolve().parents[1] / "target"
        base.mkdir(exist_ok=True)
    return tempfile.TemporaryDirectory(dir=base)


def _write(root, name, data):
    path = Path(root) / name
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return path


def _oversized(root, name, size=REQUIRED_MAX_BYTES + 1):
    path = Path(root) / name
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("wb") as handle:
        handle.seek(size - 1)
        handle.write(b"\0")
    return path


def _run(root, *arguments):
    return subprocess.run(
        [sys.executable, str(_MODULE_PATH), *arguments],
        cwd=root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )


def _git(root, *arguments):
    return subprocess.run(
        ["git", "-c", "user.name=Payload Guard", "-c", "user.email=guard@example.invalid", *arguments],
        cwd=root,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=True,
    )


class AllowedFileTest(unittest.TestCase):
    def test_source_and_markdown_pass(self):
        with _tmpdir() as root:
            _write(root, "src/lib.rs", b"pub fn answer() -> u32 { 42 }\n")
            _write(root, "docs/notes.md", b"# Notes\n\nNo payload here.\n")
            result = _run(root, "src/lib.rs", "docs/notes.md")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("0 problem(s)", result.stdout)

    def test_small_png_passes(self):
        with _tmpdir() as root:
            _write(root, "docs/evidence/small.png", PNG_1X1)
            result = _run(root, "docs/evidence/small.png")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertNotIn("PAYLOAD_GUARD_", result.stderr)


class BlockedFileTest(unittest.TestCase):
    def test_every_game_payload_extension_is_named(self):
        self.assertEqual(GAME_PAYLOAD_EXTENSIONS, REQUIRED_GAME_PAYLOAD_EXTENSIONS)
        with _tmpdir() as root:
            names = []
            for index, extension in enumerate(sorted(REQUIRED_GAME_PAYLOAD_EXTENSIONS)):
                name = f"fixtures/item-{index}{extension}"
                _write(root, name, b"not really a payload")
                names.append(name)
            result = _run(root, *names)
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        for name in names:
            self.assertIn(f"PAYLOAD_GUARD_EXTENSION: {name}", result.stderr)

    def test_pack_fingerprint_sidecar_is_named(self):
        # native_pack writes <pack>.hsh.fingerprint beside the pack.
        with _tmpdir() as root:
            _write(root, "pack.hsh.fingerprint", b"0011223344556677")
            result = _run(root, "pack.hsh.fingerprint")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "PAYLOAD_GUARD_EXTENSION: pack.hsh.fingerprint", result.stderr
        )

    def test_size_limit_is_five_megabytes(self):
        self.assertEqual(MAX_BYTES, REQUIRED_MAX_BYTES)

    def test_every_guarded_extension_is_ignored(self):
        gitignore = (Path(__file__).resolve().parents[1] / ".gitignore").read_text(
            encoding="utf-8"
        )
        ignored = set(re.findall(r"^\*(\.[A-Za-z0-9]+)\s*$", gitignore, re.MULTILINE))
        missing = sorted(GAME_PAYLOAD_EXTENSIONS - ignored)
        self.assertEqual(missing, [], f"missing from .gitignore: {missing}")

    def test_pe_magic_with_text_extension_is_named(self):
        with _tmpdir() as root:
            _write(root, "notes.txt", b"MZ" + b"\0" * 128)
            result = _run(root, "notes.txt")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_MAGIC: notes.txt", result.stderr)
        self.assertIn("PE", result.stderr)

    def test_archive_magic_with_text_extension_is_named(self):
        with _tmpdir() as root:
            _write(root, "bundle.txt", b"PK\x03\x04" + b"\0" * 64)
            result = _run(root, "bundle.txt")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_MAGIC: bundle.txt", result.stderr)
        self.assertIn("ZIP", result.stderr)

    def test_oversized_file_is_named(self):
        with _tmpdir() as root:
            _oversized(root, "docs/big.log")
            result = _run(root, "docs/big.log")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_OVERSIZED: docs/big.log", result.stderr)
        self.assertIn(str(REQUIRED_MAX_BYTES), result.stderr)

    def test_missing_path_is_named(self):
        with _tmpdir() as root:
            result = _run(root, "missing.bin")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_MISSING: missing.bin", result.stderr)


class AllowlistTest(unittest.TestCase):
    def test_recorded_oversized_evidence_png_is_allowed(self):
        with _tmpdir() as root:
            _oversized(root, "docs/evidence/large.png", REQUIRED_MAX_BYTES + 1024)
            problems = check_paths(
                ["docs/evidence/large.png"],
                root=root,
                size_allowlist={"docs/evidence/large.png": REQUIRED_MAX_BYTES + 1024},
            )
        self.assertEqual(problems, [])

    def test_allowlisted_file_over_its_recorded_size_is_still_named(self):
        with _tmpdir() as root:
            _oversized(root, "docs/evidence/large.png", REQUIRED_MAX_BYTES + 2048)
            problems = check_paths(
                ["docs/evidence/large.png"],
                root=root,
                size_allowlist={"docs/evidence/large.png": REQUIRED_MAX_BYTES + 1024},
            )
        self.assertEqual([problem.code for problem in problems], ["PAYLOAD_GUARD_OVERSIZED"])


class DiffRangeTest(unittest.TestCase):
    def test_diff_from_checks_only_added_paths(self):
        with _tmpdir() as root:
            _write(root, "keep.rs", b"fn keep() {}\n")
            _git(root, "init", "-q")
            _git(root, "add", ".")
            _git(root, "commit", "-qm", "base")
            _write(root, "added.bin", b"payload")
            _git(root, "add", "added.bin")
            _git(root, "commit", "-qm", "add payload")
            result = _run(root, "--diff-from", "HEAD~1")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_EXTENSION: added.bin", result.stderr)
        self.assertNotIn("keep.rs", result.stderr)

    def test_diff_from_catches_a_modified_payload(self):
        with _tmpdir() as root:
            _write(root, "asset.bin", b"old")
            _git(root, "init", "-q")
            _git(root, "add", ".")
            _git(root, "commit", "-qm", "base")
            _write(root, "asset.bin", b"new")
            _git(root, "add", "asset.bin")
            _git(root, "commit", "-qm", "modify payload")
            result = _run(root, "--diff-from", "HEAD~1")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_EXTENSION: asset.bin", result.stderr)

    def test_diff_from_catches_a_renamed_payload(self):
        with _tmpdir() as root:
            _write(root, "old.txt", b"payload")
            _git(root, "init", "-q")
            _git(root, "add", ".")
            _git(root, "commit", "-qm", "base")
            (Path(root) / "old.txt").rename(Path(root) / "new.bin")
            _git(root, "add", "-A")
            _git(root, "commit", "-qm", "rename payload")
            result = _run(root, "--diff-from", "HEAD~1")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_EXTENSION: new.bin", result.stderr)

    def test_diff_from_catches_pe_magic_behind_a_text_extension(self):
        with _tmpdir() as root:
            _write(root, "keep.rs", b"fn keep() {}\n")
            _git(root, "init", "-q")
            _git(root, "add", ".")
            _git(root, "commit", "-qm", "base")
            _write(root, "renamed.txt", b"MZ" + b"\0" * 64)
            _git(root, "add", "renamed.txt")
            _git(root, "commit", "-qm", "add renamed payload")
            result = _run(root, "--diff-from", "HEAD~1")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("PAYLOAD_GUARD_MAGIC: renamed.txt", result.stderr)
        self.assertIn("PE", result.stderr)

    def test_diff_from_with_no_changes_passes(self):
        with _tmpdir() as root:
            _write(root, "keep.rs", b"fn keep() {}\n")
            _git(root, "init", "-q")
            _git(root, "add", ".")
            _git(root, "commit", "-qm", "base")
            result = _run(root, "--diff-from", "HEAD")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn("0 problem(s)", result.stdout)

    def test_diff_includes_a_type_change(self):
        with _tmpdir() as root:
            _write(root, "switch.txt", b"plain")
            _git(root, "init", "-q")
            _git(root, "add", ".")
            _git(root, "commit", "-qm", "base")
            base = _git(root, "rev-parse", "HEAD").stdout.strip()
            (Path(root) / "switch.txt").unlink()
            _git(
                root,
                "update-index",
                "--add",
                "--cacheinfo",
                f"160000,{base},switch.txt",
            )
            _git(root, "commit", "-qm", "type change")
            _, paths = _mod.git_diff_paths("HEAD~1", root)
        self.assertIn("switch.txt", paths)


FIXTURE_DIR = "crates/riptide-shader/tests/fixtures/instructions"


class FixtureGuardTest(unittest.TestCase):
    def test_fixture_text_and_markdown_pass(self):
        with _tmpdir() as root:
            _write(
                root,
                f"{FIXTURE_DIR}/s_mov_b32.txt",
                b"case\nwords: be850385 bf810000\ntext: s_mov_b32 s5, 5\n"
                b"value: 0x00000005\nscc: untouched\n",
            )
            _write(root, f"{FIXTURE_DIR}/notes.md", b"# Instruction fixtures\n")
            result = _run(
                root, f"{FIXTURE_DIR}/s_mov_b32.txt", f"{FIXTURE_DIR}/notes.md"
            )
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertNotIn("PAYLOAD_GUARD_", result.stderr)

    def test_fixture_other_extension_is_named(self):
        with _tmpdir() as root:
            _write(root, f"{FIXTURE_DIR}/dump.bin", b"case\n")
            result = _run(root, f"{FIXTURE_DIR}/dump.bin")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            f"PAYLOAD_GUARD_FIXTURE_FILE: {FIXTURE_DIR}/dump.bin", result.stderr
        )

    def test_fixture_over_four_kib_is_named(self):
        with _tmpdir() as root:
            _write(
                root,
                f"{FIXTURE_DIR}/s_mov_b32.txt",
                b"#" * (int(_mod.FIXTURE_MAX_BYTES) + 1),
            )
            result = _run(root, f"{FIXTURE_DIR}/s_mov_b32.txt")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            f"PAYLOAD_GUARD_FIXTURE_SIZE: {FIXTURE_DIR}/s_mov_b32.txt",
            result.stderr,
        )
        self.assertIn(str(_mod.FIXTURE_MAX_BYTES), result.stderr)

    def test_fixture_words_line_with_three_dwords_is_named(self):
        with _tmpdir() as root:
            _write(
                root,
                f"{FIXTURE_DIR}/s_mov_b32.txt",
                b"case\nwords: 00000001 00000002 00000003\n",
            )
            result = _run(root, f"{FIXTURE_DIR}/s_mov_b32.txt")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            f"PAYLOAD_GUARD_FIXTURE_WORDS: {FIXTURE_DIR}/s_mov_b32.txt",
            result.stderr,
        )
        self.assertIn(f"at most {_mod.FIXTURE_MAX_WORDS}", result.stderr)

    def test_fixture_bom_and_indentation_do_not_hide_words(self):
        with _tmpdir() as root:
            _write(
                root,
                f"{FIXTURE_DIR}/s_mov_b32.txt",
                b"\xef\xbb\xbf    words: 11111111 22222222 33333333\n",
            )
            result = _run(root, f"{FIXTURE_DIR}/s_mov_b32.txt")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            f"PAYLOAD_GUARD_FIXTURE_WORDS: {FIXTURE_DIR}/s_mov_b32.txt",
            result.stderr,
        )

    def test_fixture_repeated_hex_prefix_is_named(self):
        with _tmpdir() as root:
            _write(
                root,
                f"{FIXTURE_DIR}/s_mov_b32.txt",
                b"case\nwords: 0x11111111 0x0x22222222\n",
            )
            result = _run(root, f"{FIXTURE_DIR}/s_mov_b32.txt")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            f"PAYLOAD_GUARD_FIXTURE_WORDS: {FIXTURE_DIR}/s_mov_b32.txt",
            result.stderr,
        )
        self.assertIn("0x0x22222222", result.stderr)

    def test_fixture_uppercase_extension_is_checked(self):
        with _tmpdir() as root:
            _write(
                root,
                f"{FIXTURE_DIR}/s_mov_b32.TXT",
                b"case\nwords: 11111111 22222222 33333333\n",
            )
            result = _run(root, f"{FIXTURE_DIR}/s_mov_b32.TXT")
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            f"PAYLOAD_GUARD_FIXTURE_WORDS: {FIXTURE_DIR}/s_mov_b32.TXT",
            result.stderr,
        )

    def test_fixture_from_nested_cwd_keeps_every_fixture_rule(self):
        cases = (
            ("dump.rs", b"case\n", "PAYLOAD_GUARD_FIXTURE_FILE"),
            (
                "large.txt",
                b"#" * (int(_mod.FIXTURE_MAX_BYTES) + 1),
                "PAYLOAD_GUARD_FIXTURE_SIZE",
            ),
            (
                "words.txt",
                b"case\nwords: 11111111 22222222 33333333\n",
                "PAYLOAD_GUARD_FIXTURE_WORDS",
            ),
            ("magic.txt", b"case\n# DXBC\n", "PAYLOAD_GUARD_FIXTURE_MAGIC"),
        )
        for name, data, code in cases:
            with self.subTest(name=name):
                with _tmpdir() as root:
                    _git(root, "init", "-q")
                    _write(root, f"{FIXTURE_DIR}/{name}", data)
                    nested = Path(root) / "crates" / "riptide-shader"
                    nested.mkdir(parents=True, exist_ok=True)
                    result = _run(nested, f"tests/fixtures/instructions/{name}")
                self.assertEqual(
                    result.returncode, 1, result.stdout + result.stderr
                )
                self.assertIn(
                    f"{code}: tests/fixtures/instructions/{name}", result.stderr
                )

    def test_fixture_container_magic_is_named_anywhere(self):
        for magic in (b"DXBC", b"DXIL", b"ACCC", b"XEX2"):
            with self.subTest(magic=magic):
                with _tmpdir() as root:
                    _write(
                        root,
                        f"{FIXTURE_DIR}/s_mov_b32.txt",
                        b"case\nwords: bf810000\n# " + magic + b"\n",
                    )
                    result = _run(root, f"{FIXTURE_DIR}/s_mov_b32.txt")
                self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
                self.assertIn(
                    f"PAYLOAD_GUARD_FIXTURE_MAGIC: {FIXTURE_DIR}/s_mov_b32.txt",
                    result.stderr,
                )
                self.assertIn(magic.decode("ascii"), result.stderr)

    def test_words_outside_the_fixture_prefix_are_not_limited(self):
        with _tmpdir() as root:
            _write(root, "docs/notes.txt", b"words: 00000001 00000002 00000003\n")
            result = _run(root, "docs/notes.txt")
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertNotIn("PAYLOAD_GUARD_", result.stderr)


if __name__ == "__main__":
    unittest.main(verbosity=2)
