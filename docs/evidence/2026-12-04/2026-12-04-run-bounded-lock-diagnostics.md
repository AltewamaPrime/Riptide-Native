command: pwsh -NoProfile -File tools/run-bounded.tests.ps1
date: 2026-12-04
host: Windows 11 Pro 10.0.26200; PowerShell 7.6.2; self-test offline; no title
result: PASS; the offline test covers cache exit 8, LOCK DIR MISSING exit 5, LOCK HELD with the lock path and exit 5, repo-relative -LockPath, the default path in a repos-nested layout, a cache parent that is a file, and VALIDATE OK exit 0 without a build, cache, or launch.
title: run-bounded lock diagnostics (#747)

# run-bounded lock diagnostics (#747)

`tools/run-bounded.ps1` hardcoded the lock at
`C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock`, and its
single `File.Open` catch mapped every failure to `LOCK HELD`. A missing lock
directory therefore looked like a held lock, and a checkout on another machine
could not name the real problem.

## Change

- `-LockPath` overrides the lock file. A relative value resolves against the
  repository root. The default is `<repo>\..\..\public-v082\tools\game.lock`.
  The maintainer checkout is `...\VIctory-research\repos\riptide-native`, so this
  resolves to the documented `...\VIctory-research\public-v082\tools\game.lock`
  without a hardcoded user path.
- `New-RunBoundedLock` checks the parent directory before opening. A missing or
  vanished directory prints `LOCK DIR MISSING: <directory>` and exits 5; a
  sharing violation prints `LOCK HELD: <lock path>` and exits 5. Other open
  failures print `LOCK ERROR` instead of claiming the lock is held.
- `-ValidateOnly` checks the title executable, the cache path, the
  cache-inside-repo refusal, the lock directory, and takes and releases the
  lock, then prints `VALIDATE OK` and exits 0. It does not build, create the
  cache, hash a runner, or launch anything.
- The successful launch path is unchanged: the build, hash checks, cache copy,
  `Start-Process`, timeout, report filters, and cleanup run in the same order.

## Offline test

`tools/run-bounded.tests.ps1` is new. It runs from a temporary working
directory, copies the script into a temporary `repos\riptide-native` layout to
prove the default lock path, and uses only a synthetic two-byte file, temporary
lock directories, and `-ValidateOnly`; it never runs cargo and never starts the
title.

```text
$ pwsh -NoProfile -File tools/run-bounded.tests.ps1
PASS run-bounded self-test
exit=0
```

On this host `pwsh` was not on `PATH`, so the exact command was:

```text
C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/run-bounded.tests.ps1
PASS run-bounded self-test
exit=0
```

## Individual refusals

The outputs below abbreviate the generated temporary directory as `<tmp>`, the
checkout root as `<repo>`, and the directory two levels above it as
`<layout-root>`.

```text
$ pwsh -NoProfile -File tools/run-bounded.ps1 -Exe <tmp>\synthetic-title.exe -Cache <repo>\target\run-bounded-manual-cache -LockPath <tmp>\missing\game.lock -ValidateOnly
CACHE INSIDE REPO: refusing to write derived data there
exit=8
```

```text
$ pwsh -NoProfile -File tools/run-bounded.ps1 -Exe <tmp>\synthetic-title.exe -Cache <tmp>\cache -LockPath <tmp>\missing\game.lock -ValidateOnly
LOCK DIR MISSING: <tmp>\missing
exit=5
```

```text
$ pwsh -NoProfile -File tools/run-bounded.ps1 -Exe <tmp>\synthetic-title.exe -Cache <tmp>\cache-held -LockPath <tmp>\held\game.lock -ValidateOnly
LOCK HELD: <tmp>\held\game.lock
exit=5
```

The held-lock case ran while the test process held the file with
`FileShare.None`.

With no `-LockPath`, the default resolved two levels above the checkout and
named the missing sibling directory, not a user-specific absolute path. The
self-test recreates the maintainer shape (`<layout-root>\repos\riptide-native`)
and expects `<layout-root>\public-v082\tools\game.lock`.

```text
$ pwsh -NoProfile -File tools/run-bounded.ps1 -Exe <tmp>\synthetic-title.exe -Cache <tmp>\cache -ValidateOnly
LOCK DIR MISSING: <layout-root>\public-v082\tools
exit=5
```

A cache path whose nearest existing parent is a file is named before the lock
is taken:

```text
$ pwsh -NoProfile -File tools/run-bounded.ps1 -Exe <tmp>\synthetic-title.exe -Cache <tmp>\blocker\cache -LockPath <tmp>\valid\game.lock -ValidateOnly
CACHE PARENT NOT A DIRECTORY: <tmp>\blocker
exit=2
lock-left=False
```

```text
$ pwsh -NoProfile -File tools/run-bounded.ps1 -Exe <tmp>\synthetic-title.exe -Cache <tmp>\cache-valid -LockPath <tmp>\valid\game.lock -ValidateOnly
VALIDATE OK: exe=<tmp>\synthetic-title.exe cache=<tmp>\cache-valid lock=<tmp>\valid\game.lock
exit=0
cache-created=False lock-left=False
```

## Gates

```text
$ pwsh -NoProfile -File tools/evidence-index.ps1
wrote docs/evidence/INDEX.md (273 entries; 0 missing dates)
exit=0
```

```text
$ pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date
exit=0
```

```text
$ pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
exit=0
```

The local `origin` is the fork and its `master` is behind `upstream/master`, so
the local changed-evidence gate uses `upstream/master`. CI checks out the
upstream repository, where `origin/master` is the PR base and the Windows job
runs `./tools/evidence-check.ps1 -Changed origin/master -Strict`.

No title was launched, and no game data or cache was created. The relative-lock
case briefly creates `tools\run-bounded-selftest-*.lock` in the repository and
removes it; no lock file was left behind.
