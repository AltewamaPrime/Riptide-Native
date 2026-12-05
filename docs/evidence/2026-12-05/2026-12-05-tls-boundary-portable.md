command: python tools/tls-boundary-check.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; PowerShell 7.6.2; WSL2 Kali Linux Python 3.14.7; GNU objdump 2.47; no GPU; no title
result: The fake disassembler is injected through a new --objdump command, all four cases pass on Windows and Linux, and KNOWN_WINDOWS_FAILURES is empty.
title: Make tls-boundary-check portable and retire its last Windows-only failure (#899, claim #900)

# Make tls-boundary-check portable and retire its last Windows-only failure (#899, claim #900)

`tools/tls-boundary-check.test.py` created a fake disassembler named `objdump`
with a `#!/usr/bin/env python3` shebang and prepended its directory to `PATH`.
On Windows, `subprocess.run(["objdump", ...])` goes through CreateProcess, which
does not run shebang scripts, so all four cases failed with `[WinError 2]`
before any tool logic ran.

## Root cause

`tools/tls-boundary-check.py` builds every disassembler argv with the bare name
`objdump` (`tools/tls-boundary-check.py:27`, `:68`, `:94` before the fix).
Windows only resolves executable files named by `PATH`, not the extensionless
Python script the test wrote, and it does not honor a shebang. The test therefore
never reached the header or disassembly parsing it asserted on.

## Fix

`tools/tls-boundary-check.py` now accepts `--objdump`, the disassembler
command, plus repeatable `--objdump-arg` arguments; the command defaults to
`objdump`, with no extra arguments by default. The three subprocess calls use that command list; the
TLS pattern, the `.text` range math, and the user-supplied-binary contract are
unchanged. The test writes a plain `fake_objdump.py` and passes
`sys.executable` plus that path through `--objdump` and `--objdump-arg`, so no
script needs the executable bit, a shebang, or `PATH`. Attached values such as
`--objdump-arg=-c` cover arguments that begin with `-`.

```diff
-def text_range(binary: Path) -> tuple[int, int]:
+def text_range(binary: Path, objdump: list[str]) -> tuple[int, int]:
     out = subprocess.run(
-        ["objdump", "-h", str(binary)],
+        [*objdump, "-h", str(binary)],
@@
+    parser.add_argument(
+        "--objdump",
+        default="objdump",
+        metavar="CMD",
+        help="disassembler command (default: objdump)",
+    )
+    parser.add_argument(
+        "--objdump-arg",
+        action="append",
+        default=[],
+        metavar="ARG",
+        help="argument for --objdump; repeat as needed; use --objdump-arg=-c "
+        "for values starting with '-'",
+    )
     args = parser.parse_args()
     try:
-        return check(args.binary)
+        return check(args.binary, [args.objdump, *args.objdump_arg])
```

```diff
-def write_fake_objdump(bin_directory: Path, header: str, disassembly: str) -> None:
-    script = bin_directory / "objdump"
+def write_fake_objdump(directory: Path, header: str, disassembly: str) -> Path:
+    script = directory / "fake_objdump.py"
     script.write_text(
-        "#!/usr/bin/env python3\n"
         "import sys\n"
@@
-    script.chmod(0o755)
+    return script
@@
-        bin_directory = Path(directory)
-        write_fake_objdump(bin_directory, header, disassembly)
-        env = os.environ.copy()
-        env["PATH"] = f"{bin_directory}{os.pathsep}{env.get('PATH', '')}"
+        script = write_fake_objdump(Path(directory), header, disassembly)
         return subprocess.run(
-            [sys.executable, TOOL, "--binary", binary],
+            [
+                sys.executable,
+                TOOL,
+                "--binary",
+                str(binary),
+                "--objdump",
+                sys.executable,
+                "--objdump-arg",
+                str(script),
+            ],
             capture_output=True,
             text=True,
-            env=env,
         )
```

All four cases and their assertions are unchanged: one instruction-start hit
exits 0 with `OK all 1 hits are instruction starts`, a mid-instruction hit exits
1 with `FAIL hit 0x2011 is not an instruction start`, no pattern exits 2 with
`no TLS load pattern hits found`, and no `.text` exits 2 with
`objdump did not report a .text section`. There is no `skipUnless`.

## Red before the fix, Windows

Run against the upstream test and tool before any edit:

```powershell
python tools\tls-boundary-check.test.py
```

```text
FAIL: test_a_binary_without_text_names_the_missing_section
AssertionError: 'objdump did not report a .text section' not found in
'tls-boundary-check: [WinError 2] El sistema no puede encontrar el archivo especificado'

FAIL: test_a_hit_mid_instruction_fails
AssertionError: 2 != 1 : tls-boundary-check: [WinError 2] El sistema no puede encontrar el archivo especificado

FAIL: test_a_text_without_the_pattern_names_the_no_hit_error
AssertionError: 'no TLS load pattern hits found' not found in
'tls-boundary-check: [WinError 2] El sistema no puede encontrar el archivo especificado'

FAIL: test_hits_that_start_instructions_pass
AssertionError: 2 != 0 : tls-boundary-check: [WinError 2] El sistema no puede encontrar el archivo especificado

Ran 4 tests in 0.336s

FAILED (failures=4)
```

Exit 1. All four fail before any tool logic runs, which is the failure this
change removes.

## Green after the fix, Windows

```powershell
python tools\tls-boundary-check.test.py
```

```text
....
----------------------------------------------------------------------
Ran 4 tests in 0.564s

OK
```

Exit 0.

## Green after the fix, WSL2 Kali Linux

```bash
cd /mnt/c/Users/Usuario/.local/share/opencode/worktree/e1240148c0a407295c60373ecfdd7f06b713d925/fix-899-tls-boundary-portable
python3 tools/tls-boundary-check.test.py
```

```text
....
----------------------------------------------------------------------
Ran 4 tests in 0.373s

OK
```

Exit 0. The same test file, without a platform branch, covers both hosts.

## Linux CI-equivalent tool-coverage, WSL2 Kali Linux

CI installs the pinned Python dependencies and runs every `tools/*.test.py`.
The same loop in a throwaway venv:

```bash
python3 -m venv /tmp/rt899-venv
/tmp/rt899-venv/bin/python -m pip install -r tools/requirements-ci.txt
/tmp/rt899-venv/bin/python tools/tool-coverage.test.py
```

```text
PASS     tls-boundary-check.test.py: 4 test(s) in 0.43s
tool-coverage: 31 tool(s): 28 covered, 3 allowlisted; 23 Python test file(s) ran, 23 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Exit 0.

## Real default objdump invocation

With no `--objdump`, the tool still runs `objdump` from `PATH`. On WSL2 Kali,
with a synthetic PE fixture outside the repository:

```bash
python3 tools/tls-boundary-check.py --binary /mnt/c/Users/Usuario/AppData/Local/Temp/rt899-baseline/fixture.dll
```

```text
hits=1 text=0x200 vma=0x180002000
OK all 1 hits are instruction starts; instructions=5
```

Exit 0. `objdump -h` and `objdump -d` were invoked by bare name through the
unchanged default; only the test supplies an override.

## Known-failure entry removed

`tools/tool-coverage.test.py` no longer lists `tls-boundary-check.test.py`:

```diff
-# This test cannot run on this Windows host because objdump is missing. It is
-# executed and named here; Linux CI runs the same loop and fails on a real
-# regression.
-KNOWN_WINDOWS_FAILURES = {
-    "tls-boundary-check.test.py": (
-        "Its fixtures call objdump, which is not on this Windows host; Linux CI "
-        "installs it."
-    ),
-}
+# Known Windows-only failures are still executed and counted. Their nonzero
+# exit is reported but not treated as a coverage failure on Windows only;
+# Linux CI still fails if one of them breaks. This list is intentionally empty.
+KNOWN_WINDOWS_FAILURES = {}
```

## Tool-coverage gate

```powershell
python tools\tool-coverage.test.py
```

Relevant excerpt (the full run names all 31 tools, 24 test files):

```text
COVERED  tls-boundary-check.py -> tls-boundary-check.test.py
PASS     tls-boundary-check.test.py: 4 test(s) in 0.64s
tool-coverage: 31 tool(s): 28 covered, 3 allowlisted; 23 Python test file(s) ran, 23 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Exit 0.

## Evidence gates

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Exit 0 for both.

## Scoped change

The change touches the checker, its test, the tool-coverage gate, this evidence
file, and the regenerated index. No TLS pattern, `.text` range math, binary
contract, other test, or source file changes.
