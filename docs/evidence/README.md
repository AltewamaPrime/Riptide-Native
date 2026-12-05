# Evidence

Everything here is produced by a command we can name. One directory per date,
`YYYY-MM-DD/`.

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

Rules:

- Logs, counts, hashes and text dumps only. **No title memory, no extracted assets, no
  frame captures.** Those stay outside the repository.
- A number that appears in `docs/STATUS.md` or a commit message must point at a file
  here, or at a primary source with a URL and date.
- Binary evidence that is ours (a rendered PNG of our own test scene) is allowed only
  if it contains no title content. When in doubt, leave it out.
- Large logs are truncated with the full command and the exact filter used to produce
  the excerpt.
