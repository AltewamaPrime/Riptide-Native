# Evidence

Everything here is produced by a command we can name. One directory per date,
`YYYY-MM-DD/`.

## Contents

- [Required header](#required-header)
- [Failed or reverted attempts](#failed-or-reverted-attempts)
- [Where the README headline comes from](#where-the-readme-headline-comes-from)
- [Header allowlist](#header-allowlist)
- [Rules](#rules)

## Required header

Every evidence entry must carry all four fields:

| Field | Value |
| --- | --- |
| `command:` | The exact command line that produced the output, as a `command:` line. Strict mode also requires a non-empty fenced block with the output. |
| `date:` | `YYYY-MM-DD` in the path or the first heading. A `date:` line is part of the header; when the path and heading both carry a date, they must agree. |
| `host:` | A `host:` line naming the machine, GPU and OS, enough to reproduce. |
| `result:` | A one-line summary of what the file shows, as a `result:` line or a `Result` heading. |

Example:

```text
command: cargo test -p riptide-mem
date: 2026-12-05
host: Windows 11, RTX 4070, Rust 1.98.1
result: all 42 tests pass
```

`tools/evidence-check.ps1 -Check -Strict` enforces the four fields.
`tools/evidence-check.ps1 -Changed <rev> -Strict` checks only entries added or
modified since `<rev>`, so untouched legacy notes are left alone.

## Failed or reverted attempts

A failed or reverted attempt is evidence when it was measured. Record it in its
own dated file with the same four-field header as any other entry. Put the
negative outcome in `result:` plainly, for example:

```text
result: rejected by the validator: Container part Program Output Signature does not match expected for module
```

Keep the entry to these points:

1. **What was tried.** Name the exact fields, values and flags, and the input or
   container. If a value was not recorded, write **UNVERIFIED**; do not
   reconstruct it from memory.
2. **The measurement that rejected it.** Give the command and the line that
   rejected the attempt, not only the conclusion.
3. **What was learned.** Name the field or assumption that mattered and the
   class that replaced it. This is the part later work reuses.
4. **What would make it succeed.** Name the missing input or the unimplemented
   instruction, or say that no code change is missing.
5. **A later contradiction is a correction, not an edit.** Never rewrite the old
   entry. Append a new dated entry, or a correction section that cites the
   earlier one and the run that contradicts it. This is the append-only rule in
   [CONTRIBUTING.md](../../CONTRIBUTING.md#evidence-discipline).

Worked example: [Run 507's OSG1 rejection](2026-12-06/2026-12-06-osg1-rejection.md).
It covers the 192 row variants, the accepted name/index form, and the conclusion
that the writer was right and the caller embedded the index in the name.

## Where the README headline comes from

The README `PSOs · draws · presents · tests` block is generated. Its source is the
newest evidence file that carries a `## Counters` block:

1. **Select.** `python tools/status-refresh.py` loads `tools/status-check.py` and
   calls `latest_report()` (`tools/status-refresh.py:66-68`). `latest_report()`
   scans `docs/evidence/**/*.md`, keeps every file that has a `## Counters` block
   with `- name=value` lines, and picks the largest `(report_date(path), path)` key
   (`tools/status-check.py:67-82`). `report_date()` returns the first `YYYY-MM-DD`
   in a path segment, or `""` when there is none (`tools/status-check.py:59-64`).
2. **Copy.** The selected block's `pso`, `draws` and `presents` are written into
   the `[progress]` table in `docs/STATUS.md` (`tools/status-refresh.py:35-62`). A
   missing or non-integer counter is left unchanged, not zeroed
   (`tools/status-refresh.py:46-49`).
3. **Render.** The same run regenerates `docs/status.svg` and the README progress
   block from `docs/STATUS.md` (`tools/status-refresh.py:76-89`;
   `tools/progress.py:101-191`). The standalone command is
   `python tools/progress.py --status docs/STATUS.md --svg docs/status.svg --readme README.md`.
4. **Publish.** The Dashboard workflow runs on every push to `master` (except a
   push that changes only `README.md` or `docs/status.svg`) and runs
   `bash tools/dashboard-commit.sh` (`.github/workflows/dashboard.yml:3-13,33-36`).
   That script runs the generators, commits `docs/STATUS.md`, `README.md` and
   `docs/status.svg` when they change, and pushes them
   (`tools/dashboard-commit.sh:13-14,71-80,100-113`).

A counters file is authoritative when it is a valid evidence entry: the four
header fields `command:`, `date:`, `host:` and `result:`
([Required header](#required-header)) plus a `## Counters` block. `date:` is
required by that contract and is checked by `tools/evidence-check.ps1`, but it
does not control selection: `report_date()` reads only the path
(`tools/status-check.py:59-64`). `tests` is not copied from a counters file; it
is the value already in `[progress]`.

Two ways to get a wrong headline:

- **Hand-editing `STATUS.md` does not stick.** The next refresh rewrites the three
  run counters from the selected block
  (`tools/status-refresh.py:51-58,84-85`), and the Dashboard commit publishes the
  result.
- **A counters file whose path has no date is silently skipped.** If no
  `YYYY-MM-DD` path segment exists, `report_date()` returns `""`
  (`tools/status-check.py:59-64`) regardless of any `date:` header; the key
  sorts before every dated entry (`tools/status-check.py:77-79`), so the file is
  never selected. The headline changes only when a newer dated counters file is
  published to `master`; until then the Dashboard keeps republishing the old
  counters. In the `2026-12-05-steady-state-counters.md` incident, the 300 s
  counters existed on `upstream/research/483-pso-gap` at `38da4dd` without
  `date:`, and did not land on `master` until `98d5a0e`; the dashboard read the
  crashed run 63 until then. Adding `date:` fixed the separate evidence-header
  violation (the #978 gate), not the selection.

## Header allowlist

`header-allowlist.txt` grandfathers entries that predate the four-field contract
and are still missing at least one field. It must not hide a new entry.

Format:

- one repo-relative path per line, for example `docs/evidence/2026-12-02/foo.md`;
- forward slashes, sorted ordinal (case-sensitive);
- UTF-8 without BOM, LF line endings, one final newline, no comments, no header.

Strict mode reads the list when the file exists. An unlisted entry that is
missing a field fails. A listed entry passes while it is still incomplete, and
fails as a stale entry once it has all four fields. A date mismatch is never
grandfathered. Regenerate after backfilling or when the list no longer matches
the tree:

```powershell
pwsh -NoProfile -File tools/evidence-check.ps1 -WriteAllowlist
```

The command rewrites `docs/evidence/header-allowlist.txt` from the current tree,
so entries that gained all four fields drop out. Do not add new entries by hand.

## Rules

- Logs, counts, hashes and text dumps only. **No title memory, no extracted assets, no
  frame captures.** Those stay outside the repository.
- A number that appears in `docs/STATUS.md` or a commit message must point at a file
  here, or at a primary source with a URL and date.
- Binary evidence that is ours (a rendered PNG of our own test scene) is allowed only
  if it contains no title content. When in doubt, leave it out.
- Large logs are truncated with the full command and the exact filter used to produce
  the excerpt.
