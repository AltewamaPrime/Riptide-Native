command: pwsh -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.tests.ps1
date: 2026-12-04
host: Windows 11 Pro x64 (10.0.26200); PowerShell 7.6.2; Windows PowerShell 5.1.26100.8115; git 2.54.0; no GPU; no title
result: Strict evidence mode now reports missing host when no host: line exists and a named date mismatch when the path and first heading dates differ; compatibility mode is byte-identical and -Changed still checks only added or modified entries.
title: Strict evidence host and date match (#810, claim #847)

# Strict evidence host and date match (#810, claim #847)

`tools/evidence-check.ps1 -Strict` now enforces two contract rules that
`docs/evidence/README.md:11` already required: every entry names its host, and a date
carried by both the path and the first heading must agree. Compatibility mode and
`-Changed` are unchanged.

## Change

- `tools/evidence-check.ps1:93` adds the `host:` header pattern.
- `tools/evidence-check.ps1:128-146` reads the first date from the relative path and
  from the first heading, requires them to agree in strict mode, and reports
  `<file>: date mismatch: path <path-date>, heading <heading-date>`.
- `tools/evidence-check.ps1:170-175` emits `missing host` only in strict mode; the
  compatibility missing-field lines and their order are unchanged.
- `tools/evidence-check.tests.ps1:125-164` adds no-host, mismatched-date, and
  matching-date fixtures.
- `tools/evidence-check.tests.ps1:218-237` asserts the strict failures and the
  compatibility pass.

## Red

The new cases failed against the unmodified checker:

```text
$ pwsh -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.tests.ps1
FAIL: strict/missing-host: exit 0, expected 1. Output:
checked 1 evidence files in strict mode; 0 missing
exit=1
```

With only the host rule added, the date case failed next:

```text
FAIL: strict/date-mismatch: exit 0, expected 1. Output:
checked 1 evidence files in strict mode; 0 missing
exit=1
```

## Green

```text
$ pwsh -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.tests.ps1
PASS valid file in default and strict mode
PASS inline command passes compatibility and fails strict
PASS README.md and INDEX.md are skipped
PASS missing command, result and date are named and exit 1
PASS strict requires host and compatibility mode does not
PASS strict rejects a path and heading date mismatch by name
PASS strict accepts matching path and heading dates
PASS missing directory exits 2
PASS -Changed skips unchanged legacy notes
PASS -Changed fails added and modified invalid entries
PASS -Changed accepts an added or modified valid entry
PASS -Changed with an unknown base exits 2
PASS evidence-check self-test
exit=0
```

## Acceptance output

The three scenarios at `2026-12-04/foo.md`:

```text
$ pwsh ... -Path <fixture> -Strict        # command/date/result/fence, no host
2026-12-04/foo.md: missing host
checked 1 evidence files in strict mode; 1 missing
exit=1

$ pwsh ... -Path <fixture> -Strict        # heading # Foo 2026-12-03, path 2026-12-04
2026-12-04/foo.md: date mismatch: path 2026-12-04, heading 2026-12-03
checked 1 evidence files in strict mode; 1 missing
exit=1

$ pwsh ... -Path <fixture>                # same mismatch entry in compatibility mode
checked 1 evidence files in compatibility mode; 0 missing
exit=0

$ pwsh ... -Path <fixture> -Strict        # host: plus both dates 2026-12-04
checked 1 evidence files in strict mode; 0 missing
exit=0
```

## Compatibility mode is unchanged

The upstream and working-tree checkers ran over all 293 existing evidence files in
compatibility mode. Stdout was identical byte for byte and both exited 1 on the same 12
pre-existing legacy failures:

```text
old_exit=1 new_exit=1
old_sha256=83BDE3F7D6B38C5BBE95DF4E79A81C7F557E3849AF96844E3F34AB5E0A8FAD62
new_sha256=83BDE3F7D6B38C5BBE95DF4E79A81C7F557E3849AF96844E3F34AB5E0A8FAD62
identical=True
```

## Changed scope

After the commit:

```text
$ pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
exit=0
```

This branch is one commit ahead of `upstream/master`; the only added evidence entry is
this file.

## Windows PowerShell 5.1

The self-test's pre-existing unknown-base case fails under Windows PowerShell 5.1 with
`git.exe : fatal: ambiguous argument 'does-not-exist...HEAD'`, because native stderr is
a terminating error under `$ErrorActionPreference = 'Stop'`. The upstream baseline test
fails identically on the same case, so this is not a regression from this change. The
new host and date assertions run before that case and passed under 5.1. The CI runner
uses PowerShell 7, where the whole self-test exits 0.
