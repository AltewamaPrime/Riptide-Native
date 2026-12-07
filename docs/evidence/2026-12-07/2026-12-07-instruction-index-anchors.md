command: cargo test --locked -p riptide-shader instruction_fixtures; cargo fmt --all -- --check; python C:\Users\Usuario\AppData\Local\Temp\opencode\instruction_index_check.py .; python tools/citation-check.py; python tools/anchor-check.py; python tools/payload-guard.py --diff-from upstream/master; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict; git diff --check upstream/master...HEAD
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080, AMD Radeon(TM) Graphics; Rust 1.98.1 (x86_64-pc-windows-msvc); no GPU workload and no title launch
result: all 29 instruction INDEX rows now cite the line that names their lowering handler; the one-off checker reports 29 current and 0 stale, and the fixture, fmt, citation, anchor, payload and evidence gates pass
title: Re-anchor the instruction INDEX lowering links (#1413, claim #1425)

# Re-anchor the instruction INDEX lowering links (#1413, claim #1425)

`docs/specs/instructions/INDEX.md` links every mnemonic to the line of its
handler in `crates/riptide-shader/src/emit/lower.rs`. Recent mnemonic merges
inserted arms above the older ones, so the links drifted to unrelated code.
This change updates the links only. The four status columns and every other
row field are unchanged, and no Rust source is touched.

## Before and after

The issue measured 27 stale rows on `f955b89b`. Two rows still landed there:
`s_flbit_i32_b64` and `s_movrels_b32`. The wave-local commit `714835b5`
(#1416) then added a two-line comment and re-wrapped the multiply arm, which
shifted both handlers down by four lines, so on the base revision `4b0edb23`
all 29 rows were stale. The table below lists all 29 rows, including the 27
from the issue.

| Mnemonic | Before | After |
| --- | --- | --- |
| `s_mov_b32` | 7265 | 7319 |
| `s_bfe_u32` | 7358 | 7477 |
| `s_bfe_u64` | 7106 | 7160 |
| `s_bfe_i64` | 7106 | 7160 |
| `s_pack_ll_b32_b16` | 7366 | 7485 |
| `s_pack_lh_b32_b16` | 7366 | 7485 |
| `s_pack_hh_b32_b16` | 7366 | 7485 |
| `s_bfm_b64` | 7168 | 7222 |
| `s_bcnt0_i32_b32` | 7338 | 7448 |
| `s_bcnt0_i32_b64` | 6986 | 7017 |
| `s_ff0_i32_b32` | 7338 | 7448 |
| `s_ff0_i32_b64` | 7009 | 7040 |
| `s_flbit_i32_b64` | 7061 | 7065 |
| `s_bitset0_b64` | 7194 | 7248 |
| `s_bitset1_b64` | 7194 | 7248 |
| `s_brev_b64` | 7034 | 7088 |
| `s_bitreplicate_b64_b32` | 6949 | 6980 |
| `s_absdiff_i32` | 7441 | 7560 |
| `s_cmov_b32` | 7303 | 7370 |
| `s_cmovk_i32` | 7311 | 7378 |
| `s_movrels_b32` | 7316 | 7320 |
| `s_sext_i32_i16` | 7401 | 7468 |
| `v_mad_u32_u16` | 11545 | 11702 |
| `v_mad_i32_i16` | 11545 | 11702 |
| `v_add_nc_i32` | 11422 | 11536 |
| `v_mul_lo_i32` | 11477 | 11521 |
| `v_mad_i64_i32` | 9544 | 9620 |
| `v_cvt_pknorm_u16_f32` | 11807 | 11885 |
| `v_cvt_pk_u16_u32` | 10201 | 10277 |

Each new line names the row's mnemonic. Most are shared match arms, for
example `"s_pack_ll_b32_b16" | "s_pack_lh_b32_b16" | "s_pack_hh_b32_b16" =>`
at `lower.rs:7485`. `s_bitreplicate_b64_b32` is handled by an `if name ==`
block rather than a match arm, so its row cites the line that opens that block
(`lower.rs:6980`).

## Checker

The check was a one-off script at
`C:\Users\Usuario\AppData\Local\Temp\opencode\instruction_index_check.py`, not
committed. It parses every table row's `lower.rs:NNNN` link and requires the
cited line to contain the quoted mnemonic and either a match-arm `=>` or the
`if name == "..."` handler opening. The body is:

```python
import re
import subprocess
import sys
from pathlib import Path

root = Path(sys.argv[1])
rev = sys.argv[2] if len(sys.argv) > 2 else None


def read(path):
    if rev:
        return subprocess.check_output(
            ["git", "-C", str(root), "show", f"{rev}:{path}"], text=True
        )
    return (root / path).read_text(encoding="utf-8")


rows = []
for raw in read("docs/specs/instructions/INDEX.md").splitlines():
    m = re.match(r"^\| `([^`]+)` \|.*\[`lower\.rs:(\d+)`\]", raw)
    if m:
        rows.append((m.group(1), int(m.group(2))))

lower = read("crates/riptide-shader/src/emit/lower.rs").splitlines()
stale = 0
for mnemonic, cited in rows:
    text = lower[cited - 1] if cited <= len(lower) else ""
    quoted = f'"{mnemonic}"' in text
    handler = re.search(r'if\s+name\s*==\s*"' + re.escape(mnemonic) + r'"', text)
    opens = "=>" in text or handler is not None
    ok = quoted and opens
    stale += not ok
    print(("OK" if ok else "STALE") + f"\t{mnemonic}\t{cited}")
print(f"\nrows={len(rows)} stale={stale} current={len(rows) - stale}")
```

On the base revision:

```text
rows=29 stale=29 current=0
```

At the parent of `714835b5` (`f76bfb15`), the same check reports the issue's
count:

```text
rows=29 stale=27 current=2
```

After the change:

```text
OK	s_mov_b32	7319
OK	s_bfe_u32	7477
OK	s_bfe_u64	7160
OK	s_bfe_i64	7160
OK	s_pack_ll_b32_b16	7485
OK	s_pack_lh_b32_b16	7485
OK	s_pack_hh_b32_b16	7485
OK	s_bfm_b64	7222
OK	s_bcnt0_i32_b32	7448
OK	s_bcnt0_i32_b64	7017
OK	s_ff0_i32_b32	7448
OK	s_ff0_i32_b64	7040
OK	s_flbit_i32_b64	7065
OK	s_bitset0_b64	7248
OK	s_bitset1_b64	7248
OK	s_brev_b64	7088
OK	s_bitreplicate_b64_b32	6980
OK	s_absdiff_i32	7560
OK	s_cmov_b32	7370
OK	s_cmovk_i32	7378
OK	s_movrels_b32	7320
OK	s_sext_i32_i16	7468
OK	v_mad_u32_u16	11702
OK	v_mad_i32_i16	11702
OK	v_add_nc_i32	11536
OK	v_mul_lo_i32	11521
OK	v_mad_i64_i32	9620
OK	v_cvt_pknorm_u16_f32	11885
OK	v_cvt_pk_u16_u32	10277

rows=29 stale=0 current=29
```

The issue prefers a committed guard that would fail when a later arm shifts a
link. That guard is outside this claim's file list (`INDEX.md` plus evidence
only), so it remains a follow-up; the script above is recorded so the same
check can be repeated.

## Passing run

```text
> cargo test --locked -p riptide-shader instruction_fixtures
running 1 test
test emit::instruction_fixtures::instruction_fixtures_match_their_expected_values ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 235 filtered out; finished in 0.12s
```

This is the relevant excerpt; cargo also prints the 0-test binaries.

## Gates

```text
> cargo fmt --all -- --check
(no output; exit 0)

> python tools/citation-check.py
citation-check: checked 448 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

> python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 456 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

> python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

> powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing; allowlist 143 entries, 0 stale

> git diff --check upstream/master...HEAD
(exit 0, no output)
```

The post-commit `--diff-from upstream/master` payload run and the
`evidence-check.ps1 -Changed upstream/master -Strict` run were re-run after
this file was staged; both outputs above are from the committed head.

## Scope

Changed:

- `docs/specs/instructions/INDEX.md` (29 lowering links)
- `docs/evidence/2026-12-07/2026-12-07-instruction-index-anchors.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

Not changed: `crates/riptide-shader/src/emit/lower.rs`, any other Rust source,
any other documentation, game data, `AGENTS.md` and `.workspace`. No title
launch and no GPU workload were used.
