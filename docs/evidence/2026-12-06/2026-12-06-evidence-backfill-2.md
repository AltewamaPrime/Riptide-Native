command: python tools/evidence-backfill.py --report
date: 2026-12-06
host: Windows 11 Pro 10.0.26200; Python 3.14.5; PowerShell 7.6.2; docs only; no GPU; no title
result: the report lists one completable file, 2026-12-02-n5-row.md, which stays allowlisted as a command fragment with two different outcomes; the nine files from the after-first-pass batch already have complete four-field headers after #1007, so the allowlist stays 172.
title: Evidence header backfill batch 2 audit (#1073, claim #1074)

# Evidence header backfill batch 2 audit (#1073, claim #1074)

This entry records the pass requested by #1073 and claimed in #1074. The
checker and the backfill tool were not edited. No evidence header changed in
this pass. The report's completable screen is exhausted because #1007 already
completed nine of the ten files from the after-first-pass batch, and the one
remaining file is the fragment #1007 rejected on purpose.

## Report

The report ran against the 172-entry allowlist:

```text
files scanned: 172
command: 159 missing, 48 with a candidate, 111 without
date: 0 missing, 0 with a candidate, 0 mismatch
host: 154 missing, 5 with a candidate, 149 without
result: 114 missing, 44 with a candidate, 70 without
completable by header only: 1
```

The one completable file is `docs/evidence/2026-12-02/2026-12-02-n5-row.md`.
It is the same file #1007 left allowlisted for the same reason. The other 171
entries miss at least one field with no candidate the report quotes.

## The ten files from the after-first-pass batch

The report that followed the first pass listed ten files as completable by
header only. #1007 completed nine of them and left `n5-row` allowlisted. A
fresh report now returns only that file, so this batch has no new header to
add. The nine completed files already carry the four-field header; the quoted
command below is the value #1007 added.

| File | Status | Quoted source line |
| --- | --- | --- |
| `2026-12-02-gpu-graphics-pso.md` | complete in #1007 | `cargo test --locked -p riptide-render --test gpu_pso --target x86_64-pc-windows-gnu --no-run` |
| `2026-12-02-gpu-pso.md` | complete in #1007 | `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --lib --no-run` |
| `2026-12-02-gpu-readback.md` | complete in #1007 | `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_barrier_readback --no-run` |
| `2026-12-02-mem-budget.md` | complete in #1007 | `cargo test -p riptide-mem --test budget` |
| `2026-12-03-compute-dispatch.md` | complete in #1007 | `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_barrier_readback --no-run` |
| `2026-12-03-detile-gpu-readback.md` | complete in #1007 | `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_barrier_readback --no-run` |
| `2026-12-03-gpu-draw.md` | complete in #1007 | `cargo test --locked -p riptide-render --test gpu_draw --target x86_64-pc-windows-gnu --no-run` |
| `2026-12-03-gpu-fence-handoff.md` | complete in #1007 | `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_fence_handoff --no-run` |
| `2026-12-03-gpu-indirect-dispatch.md` | complete in #1007 | `cargo test --locked -p riptide-render --test gpu_indirect --target x86_64-pc-windows-gnu --no-run` |
| `2026-12-02-n5-row.md` | rejected | `cargo run -q -p riptide-render --example n5_row -- "${common[@]}" \` (L24) |

## Rejected candidate

`2026-12-02-n5-row.md` stays allowlisted. The report's first command
candidate is line 24:

```text
cargo run -q -p riptide-render --example n5_row -- "${common[@]}" \
```

That is the first line of a two-line shell command. It ends with a backslash
and cannot be a one-line `command:` value. The next command candidate repeats
the fragment at line 26. The later complete commands, such as
`python3 tools/measurement-log.py "$fixtures/synthetic.jsonl"` at line 38,
are the checker commands, not the command that produced the JSONL. The file
also reports two outcomes, exit 0 for the synthetic row and exit 1 for the
invalid row, so no single `result:` line states the file's result. The
`Exit 0:` candidate at line 45 is a label, not a one-line summary. No value
was inferred.

## Verification

The strict check passes on both PowerShell versions. The allowlist was
regenerated, not hand-edited, and still has 172 entries.

```text
$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 328 evidence files in strict mode; 0 missing; allowlist 172 entries, 0 stale

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Check -Strict
checked 328 evidence files in strict mode; 0 missing; allowlist 172 entries, 0 stale

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -WriteAllowlist
wrote docs/evidence/header-allowlist.txt (172 entries)

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 172 entries, 0 stale
```

The evidence index is regenerated by the same script:

```text
$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1
wrote docs/evidence/INDEX.md (328 entries; 0 missing dates)

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date
```

`tools/evidence-check.ps1 -Changed upstream/master -Strict` passes for the new
entry. `git diff --stat upstream/master...HEAD` shows only this entry and the
regenerated `docs/evidence/INDEX.md`; `docs/evidence/header-allowlist.txt` is
unchanged at 172 entries.
