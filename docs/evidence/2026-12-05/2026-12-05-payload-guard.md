command: python tools/payload-guard.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; git 2.54.0.windows.1; no GPU; no title
result: The payload guard rejects a .bin file, a PE blob renamed to .txt, an archive renamed to .txt and a 6 MB file with named errors; normal source, Markdown and a small PNG pass; 17 self-tests pass, the tool-coverage gate reports the guard covered, and the Windows job runs the self-test and the PR-diff check.
title: Block game payloads and oversized files in a PR diff (#942, claim #945)

# Block game payloads and oversized files in a PR diff (#942, claim #945)

`tools/payload-guard.py` fails a changed/added path with a named error when
its extension is a game or derived payload, when it is larger than 5 MB and
not size-allowlisted, or when its first bytes are a PE image or an archive
signature. The extension rule is one constant, `GAME_PAYLOAD_EXTENSIONS`; the
test imports it and pins all 14 names independently, so a weakened constant
fails the test.

`.gitignore` is the source of truth for the repository's game/derived payload
coverage. The new archive lines (`*.xex *.rpf *.pak *.pak2 *.sga *.wad *.bik
*.bk2`) join the existing `*.bin *.hsh *.xvd *.xvc *.dll *.pdb` lines.
`test_every_guarded_extension_is_ignored` reads `.gitignore` and fails if any
guarded extension loses its ignore line, so the two files cannot drift.

## Named errors

- `PAYLOAD_GUARD_EXTENSION` for `.bin .hsh .xvd .xex .xvc .rpf .pak .pak2 .sga .wad .bik .bk2 .dll .pdb`.
- `PAYLOAD_GUARD_OVERSIZED` for a file over `5_000_000` bytes without an entry in `SIZE_ALLOWLIST`.
- `PAYLOAD_GUARD_MAGIC` for a leading PE (`MZ`), ZIP, RAR, 7z, gzip, bzip2, xz, zstd, CAB, OLE or XEX signature.
- `PAYLOAD_GUARD_MISSING` for a path that is not a regular file.

`SIZE_ALLOWLIST` is empty because no evidence PNG in this tree is above the
cap. It takes exact repository-relative paths and the reviewed size; the test
shows an allowlisted oversized PNG passing and the same path failing once it
grows past its recorded size.

## RED

The test was written before the guard:

```text
python tools/payload-guard.test.py
FileNotFoundError: [Errno 2] No such file or directory:
...\tools\payload-guard.py
```

## GREEN

```powershell
python tools/payload-guard.test.py
```

```text
test_small_png_passes (__main__.AllowedFileTest.test_small_png_passes) ... ok
test_source_and_markdown_pass (__main__.AllowedFileTest.test_source_and_markdown_pass) ... ok
test_allowlisted_file_over_its_recorded_size_is_still_named (__main__.AllowlistTest.test_allowlisted_file_over_its_recorded_size_is_still_named) ... ok
test_recorded_oversized_evidence_png_is_allowed (__main__.AllowlistTest.test_recorded_oversized_evidence_png_is_allowed) ... ok
test_archive_magic_with_text_extension_is_named (__main__.BlockedFileTest.test_archive_magic_with_text_extension_is_named) ... ok
test_every_game_payload_extension_is_named (__main__.BlockedFileTest.test_every_game_payload_extension_is_named) ... ok
test_every_guarded_extension_is_ignored (__main__.BlockedFileTest.test_every_guarded_extension_is_ignored) ... ok
test_missing_path_is_named (__main__.BlockedFileTest.test_missing_path_is_named) ... ok
test_oversized_file_is_named (__main__.BlockedFileTest.test_oversized_file_is_named) ... ok
test_pe_magic_with_text_extension_is_named (__main__.BlockedFileTest.test_pe_magic_with_text_extension_is_named) ... ok
test_size_limit_is_five_megabytes (__main__.BlockedFileTest.test_size_limit_is_five_megabytes) ... ok
test_diff_from_catches_a_modified_payload (__main__.DiffRangeTest.test_diff_from_catches_a_modified_payload) ... ok
test_diff_from_catches_a_renamed_payload (__main__.DiffRangeTest.test_diff_from_catches_a_renamed_payload) ... ok
test_diff_from_catches_pe_magic_behind_a_text_extension (__main__.DiffRangeTest.test_diff_from_catches_pe_magic_behind_a_text_extension) ... ok
test_diff_from_checks_only_added_paths (__main__.DiffRangeTest.test_diff_from_checks_only_added_paths) ... ok
test_diff_from_with_no_changes_passes (__main__.DiffRangeTest.test_diff_from_with_no_changes_passes) ... ok
test_diff_includes_a_type_change (__main__.DiffRangeTest.test_diff_includes_a_type_change) ... ok

----------------------------------------------------------------------
Ran 17 tests in 2.667s

OK
```

## Acceptance fixtures

The fixtures are generated in `target/payload-guard-evidence` and removed
after the run. Nothing binary is committed.

```powershell
$repo = (Get-Location).Path
$root = Join-Path $repo 'target\payload-guard-evidence'
if (Test-Path $root) { Remove-Item -Recurse -Force $root }
New-Item -ItemType Directory -Path $root | Out-Null
Set-Content -LiteralPath (Join-Path $root 'allowed.rs') -Value 'fn main() {}' -NoNewline
Set-Content -LiteralPath (Join-Path $root 'allowed.md') -Value '# ok' -NoNewline
[System.IO.File]::WriteAllBytes((Join-Path $root 'allowed.png'), [byte[]](0x89,0x50,0x4e,0x47,0x0d,0x0a,0x1a,0x0a))
[System.IO.File]::WriteAllBytes((Join-Path $root 'payload.bin'), [byte[]](0x00,0x01,0x02))
[System.IO.File]::WriteAllBytes((Join-Path $root 'renamed.txt'), [System.Text.Encoding]::ASCII.GetBytes('MZ' + ('0' * 64)))
$big = [System.IO.File]::Create((Join-Path $root 'big.log')); $big.SetLength(6MB); $big.Close()
Push-Location $root
python "$repo\tools\payload-guard.py" allowed.rs allowed.md allowed.png
Write-Output "allowed-exit=$LASTEXITCODE"
python "$repo\tools\payload-guard.py" payload.bin
Write-Output "bin-exit=$LASTEXITCODE"
python "$repo\tools\payload-guard.py" renamed.txt
Write-Output "mz-exit=$LASTEXITCODE"
python "$repo\tools\payload-guard.py" big.log
Write-Output "big-exit=$LASTEXITCODE"
Pop-Location
Remove-Item -Recurse -Force $root
```

```text
payload-guard: checked 3 path(s); 0 problem(s)
allowed-exit=0
PAYLOAD_GUARD_EXTENSION: payload.bin: extension .bin is a game or derived payload
payload-guard: checked 1 path(s); 1 problem(s)
bin-exit=1
PAYLOAD_GUARD_MAGIC: renamed.txt: starts with PE magic b'MZ'
payload-guard: checked 1 path(s); 1 problem(s)
mz-exit=1
PAYLOAD_GUARD_OVERSIZED: big.log: 6291456 bytes exceeds the 5000000-byte limit
payload-guard: checked 1 path(s); 1 problem(s)
big-exit=1
```

`test_archive_magic_with_text_extension_is_named` covers the archive branch
with a ZIP signature in a `.txt` file. The diff tests build two-commit
repositories and show `--diff-from HEAD~1` naming an added `.bin`, a modified
`.bin`, and a renamed `new.bin`, and not the unchanged `.rs`.
`test_diff_from_catches_pe_magic_behind_a_text_extension` adds an `MZ` file as
`renamed.txt` and proves the magic check runs on the diff path.
`test_diff_includes_a_type_change` stores a gitlink over a regular file and
asserts the `ACMRT` filter returns the `T` path instead of dropping it.

No binary fixture is committed. Every fixture is written under the test's
temporary directory and removed with it; `git ls-files` lists no `.bin`,
`.hsh`, `.xvd`, `.xex`, `.xvc`, `.rpf`, `.pak`, `.pak2`, `.sga`, `.wad`,
`.bik`, `.bk2`, `.dll` or `.pdb` file in this change.

## Coverage

```powershell
python tools/tool-coverage.test.py
```

```text
COVERED  payload-guard.py -> payload-guard.test.py
...
PASS     payload-guard.test.py: 17 test(s) in 2.76s
...
tool-coverage: 32 tool(s): 29 covered, 3 allowlisted; 24 Python test file(s) ran, 24 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Exit 0. The coverage gate finds the test sibling without a new allowlist or
scope entry.

## Windows CI

```diff
@@ -67,6 +67,15 @@ jobs:
       - name: Self-test the offline tools
         run: python tools/tool-coverage.test.py

+      # The guard rejects game/derived extensions, files over 5 MB and
+      # renamed PE/archive blobs in the changed paths (#942).
+      - name: Self-test the payload guard
+        run: python tools/payload-guard.test.py
+
+      - name: Check this PR's changed files
+        if: github.event_name == 'pull_request'
+        run: python tools/payload-guard.py --diff-from origin/master
+
       - name: Install the pinned Rust toolchain
```

The pull-request step uses the same `origin/master` base as the changed-evidence
step above it. `CONTRIBUTING.md` names the guard in rule 1.

## Evidence gates

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
git diff --check
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Both evidence commands exit 0. `git diff --check` reports no whitespace errors.
