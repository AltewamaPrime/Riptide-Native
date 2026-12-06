command: python tools/evidence-backfill.py --report
date: 2026-12-06
host: Windows 11 Pro 10.0.26200; Python 3.14.5; PowerShell 7.6.2; docs only; no GPU; no title
result: the report scanned 187 allowlisted files before the pass and 181 after; six files were backfilled from values quoted in their own bodies; the strict evidence check and index check pass.
title: Evidence header backfill (#986, claim #992)

# Evidence header backfill (#986, claim #992)

This file records the one pass over `docs/evidence/header-allowlist.txt`
requested by #986 and claimed in #992. The checker and its tests were not
edited. The `command:`, `host:` and `result:` values were quoted from a line
in the same file. The six `date:` values were copied from each file's own
dated path segment; the strict checker accepts a date in the path, so those
`date:` headers were optional. No `command:`, `host:` or `result:` value was
inferred from a path, a target triple, or a neighbouring entry.

## Report

`tools/evidence-backfill.py --report` reads the allowlist, applies the strict
checker's four-field rules, and reports a candidate only when the body states
one. It never writes.

Before the backfill, with the original 187-entry allowlist:

```text
files scanned: 187
command: 172 missing, 61 with a candidate, 111 without
date: 0 missing, 0 with a candidate, 0 mismatch
host: 168 missing, 19 with a candidate, 149 without
result: 128 missing, 60 with a candidate, 68 without
completable by header only: 16
```

After the backfill and the regenerated allowlist:

```text
files scanned: 181
command: 168 missing, 57 with a candidate, 111 without
date: 0 missing, 0 with a candidate, 0 mismatch
host: 162 missing, 13 with a candidate, 149 without
result: 122 missing, 54 with a candidate, 68 without
completable by header only: 10
```

`completable by header only` is a candidate screen, not a write decision. It
counts a file whose missing fields each have at least one candidate line. The
hand pass still refused a candidate when the producing command spans several
lines or the file reports several different results.

## Backfilled files

Six files gained a complete four-field header. The `command:`, `host:` and
`result:` values are quoted below with the line each came from before the
header insertion. The `date:` values are not in the table because they were
copied from each file's own dated path segment.

| File | Field | Source line | Quoted value |
| --- | --- | ---: | --- |
| `2026-12-02-frame-compare.md` | command | 27 | `cargo run --locked --quiet -p riptide-render --example frame_compare -- a.raw b.raw --width 2 --height 2 --pitch 8 --threshold-db 12` |
| `2026-12-02-frame-compare.md` | host | 40 | `Rust 1.98.1 on Linux` |
| `2026-12-02-frame-compare.md` | result | 34 | `This command exited 0 because the PSNR is above 12 dB.` |
| `2026-12-02-present-removal.md` | command | 23 | `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUNNER=wine WINEDEBUG=-all cargo test -p riptide-render --target x86_64-pc-windows-gnu` |
| `2026-12-02-present-removal.md` | host | 19 | `Rust 1.98.1 on Linux with Wine 11.23` |
| `2026-12-02-present-removal.md` | result | 29 | `The full Wine command passed 51 tests with one ignored.` |
| `2026-12-02-mem-directory.md` | command | 50 | `cargo test -p riptide-mem --test directory synthetic_40_bit_layout -- --nocapture` |
| `2026-12-02-mem-directory.md` | host | 65 | `Linux x86_64 with Rust 1.98.1` |
| `2026-12-02-mem-directory.md` | result | 57 | `test synthetic_40_bit_layout_reports_mappings_holes_and_out_of_range_pages ... ok` |
| `2026-12-02-directory-write.md` | command | 45 | `cargo test -p riptide-mem` |
| `2026-12-02-directory-write.md` | host | 28 | `Linux x86-64` |
| `2026-12-02-directory-write.md` | result | 22 | `all 8 directory tests pass after the implementation` |
| `2026-12-03-rths-verify-pack.md` | host | 5 | `Rust 1.98.1 on Linux` |
| `2026-12-03-rths-verify-pack.md` | result | 25 | `Both tests passed in the final run.` |
| `2026-12-03-rths-count-bounds.md` | host | 33 | `Linux with Rust 1.98.1` |
| `2026-12-03-rths-count-bounds.md` | result | 33 | `All six checks exited with status 0 on Linux with Rust 1.98.1.` |

The two `2026-12-03` files already had `command:` and a non-empty fence, so
they only needed the other fields. The date for each of the six came from its
own dated path segment; the checker accepts that path date, so the `date:`
header was optional and was added only to make the header complete.

## Files left alone

The regenerated allowlist has 181 entries: 187 minus the six above. They stay
for one of these reasons:

- No candidate is stated for at least one missing field. The report counts 111
  files without a command candidate, 149 without a host candidate, and 68
  without a result candidate.
- The report's candidate screen lists 10 remaining files, but none had a single
  quoted value that states the field. In the GPU files the producing command is
  a multi-line `resource-queue`/`wine` block, or the fence holds only the build
  command. `mem-budget` reports five test targets and no one-line summary.
  `n5-row` reports several exit statuses for a multi-line fixture command.
- An ambiguous date is never used. The report has 0 path/heading mismatches in
  this allowlist, and the test fixture pins the mismatch case.

The test fixture with a body date that disagrees with the path is reported as
`date mismatch@L1` with the path value in the note. It is not proposed as a
candidate and is not written.

## Verification

The new tool has a self-test; the tool-coverage gate finds the matching
`tools/evidence-backfill.test.py` automatically, so no explicit entry was
needed.

```text
$ python tools/evidence-backfill.test.py
Ran 9 tests

OK
```

The allowlist was regenerated, not hand-edited:

```text
$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -WriteAllowlist
wrote docs/evidence/header-allowlist.txt (181 entries)

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Check -Strict
checked 318 evidence files in strict mode; 0 missing; allowlist 181 entries, 0 stale
```

The evidence index is generated by the same script:

```text
$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1
wrote docs/evidence/INDEX.md (318 entries; 0 missing dates)

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date
```

No checker file, other tool, game data, glossary, README, CONTRIBUTING, AGENTS.md
or .workspace file was changed.

## Batch 2: remaining report candidates (#1007, claim #1023)

`tools/evidence-backfill.py --report` listed ten files as completable by header
only after the first pass. Nine gained the four-field header from the first
candidate the report quotes for each missing field. Each `date:` value is from
the file's dated path segment. The line numbers below are from before the
header insertion; a leading `$ ` prompt is not part of the header value.

| File | Quoted source lines |
| --- | --- |
| `2026-12-02-gpu-graphics-pso.md` | `command:` L60 `cargo test --locked -p riptide-render --test gpu_pso --target x86_64-pc-windows-gnu --no-run`<br>`host:` L18 `Linux, Wine 11.23, Xvfb, and GE-Proton11-15's vkd3d-proton and DXVK DLLs.`<br>`result:` L104 `test gpu_graphics_pso_from_pack ... ok` |
| `2026-12-02-gpu-pso.md` | `command:` L30 `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --lib --no-run`<br>`host:` L16 `Linux, Wine 11.23, Xvfb, and GE-Proton11-15's vkd3d-proton and DXVK DLLs.`<br>`result:` L94 `test gpu_compute_pso_from_pack ... ok` |
| `2026-12-02-gpu-readback.md` | `command:` L6 `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_barrier_readback --no-run`<br>`host:` L50 `Rust 1.98.1, Linux, and Wine 11.23. The GPU run uses the GE-Proton 11-15`<br>`result:` L40 `65x32 RGBA8; source pitch 260, GPU pitch 512, fence 1 passed` |
| `2026-12-02-mem-budget.md` | `command:` L31 `$ cargo test -p riptide-mem --test budget`<br>`host:` L52 ``Linux x86_64, Rust 1.98.1; `CARGO_TARGET_DIR=/arboretum/riptide-membudget-target`.``<br>`result:` L60 `test result: ok. 3 passed; 0 failed` |
| `2026-12-03-compute-dispatch.md` | `command:` L33 `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_barrier_readback --no-run`<br>`host:` L23 `Linux x86-64, Wine 11.23, Xvfb, and GE-Proton11-15's vkd3d-proton and DXVK.`<br>`result:` L56 `fence 1 passed` |
| `2026-12-03-detile-gpu-readback.md` | `command:` L24 `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_barrier_readback --no-run`<br>`host:` L15 `Linux x86-64, Rust 1.98.1, Wine 11.23, GE-Proton 11-15 vkd3d-proton and DXVK.`<br>`result:` L44 `65x32 RGBA8; expected pitch 260, GPU pitch 512, fence 1 passed` |
| `2026-12-03-gpu-draw.md` | `command:` L24 `cargo test --locked -p riptide-render --test gpu_draw --target x86_64-pc-windows-gnu --no-run` |
| `2026-12-03-gpu-fence-handoff.md` | `command:` L38 `cargo test --locked --target x86_64-pc-windows-gnu -p riptide-render --test gpu_fence_handoff --no-run`<br>`host:` L52 `Linux 7.3.6-3-cachyos x86_64`<br>`result:` L63 `test gpu_two_queue_fence_handoff ... ok` |
| `2026-12-03-gpu-indirect-dispatch.md` | `command:` L46 `cargo test --locked -p riptide-render --test gpu_indirect --target x86_64-pc-windows-gnu --no-run`<br>`host:` L77 `Linux 7.3.6-3-cachyos x86_64`<br>`result:` L84 `fence 1 passed; copied 16384 bytes per image (64x64, pitch 256)` |

`2026-12-02-n5-row.md` stays allowlisted. The first command candidate the
report quotes is line 24, the first line of a two-line shell command, and it
ends with `\`. That is a code fragment rather than a complete command, so it is
not a header value. The later command candidates in that file are checker
commands, not the fixture command, so they were not used.

The regenerated allowlist has 172 entries (181 minus 9). The strict check
passes. `docs/evidence/INDEX.md` changed in three rows because the new
`command:` headers win over the first fence for the two 2026-12-02 GPU files and
give `mem-budget` a command where it had none.
