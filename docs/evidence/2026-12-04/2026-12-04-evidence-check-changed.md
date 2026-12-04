command: pwsh -NoProfile -File tools/evidence-check.tests.ps1
date: 2026-12-04
host: WSL/Linux; PowerShell 7.7.0; git 2.x; no network; no title
result: The self-test passes, including unchanged legacy skip, added and modified invalid entries failing by name, a modified valid entry passing, and an unknown base exiting 2.
title: Changed-only evidence contract (#566)

# Changed-only evidence contract (#566)

`tools/evidence-check.ps1` gains `-Changed <base>`: it resolves the repository from
the evidence path and keeps only `.md` files that `git diff --name-only
--diff-filter=AM <base>...HEAD` reports as added or modified. Unchanged legacy notes
are skipped. The Windows job runs it with `-Changed origin/master -Strict` after a
full-history checkout.

```text
$ pwsh -NoProfile -File tools/evidence-check.tests.ps1
PASS valid file in default and strict mode
PASS inline command passes compatibility and fails strict
PASS README.md and INDEX.md are skipped
PASS missing command, result and date are named and exit 1
PASS missing directory exits 2
PASS -Changed skips unchanged legacy notes
PASS -Changed fails added and modified invalid entries
PASS -Changed accepts an added or modified valid entry
PASS -Changed with an unknown base exits 2
PASS evidence-check self-test
exit=0
```

The changed-only cases run in a temporary git repository: the base commit holds an
invalid legacy note that stays untouched, then a committed added note, a modified valid
note, a modified legacy note, and finally an unknown base revision. The exit codes are
0, 1, 0, 1 and 2 respectively.

The same command over this branch, based on `upstream/master`, checks only this entry:

```text
$ pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
exit=0
```

The local `origin` is the fork and its `master` is stale, so the local run uses
`upstream/master`; CI checks out the upstream repository, where `origin/master` is the
PR base and the Windows job runs the exact `-Changed origin/master -Strict` command.
