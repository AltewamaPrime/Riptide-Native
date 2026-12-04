command: python tools/wall-lookup.py --self-test && python tools/wall-lookup.py --scan docs/evidence
date: 2026-12-04
host: Windows 11 Pro 10.0.26200; Python 3.14.5; PowerShell 7.6.2; offline, no GPU, no title
result: PASS; the self-test reports 10/10 evidence paths, the unrelated-log fixture matches no signature, the renamed-file case exits 1 naming the signature, and the bounded docs/evidence scan exits 0.
title: wall-lookup evidence paths and negative self-test (#745, claim #797)

# wall-lookup evidence paths and negative self-test (#745, claim #797)

`tools/wall-lookup.py` hardcodes one evidence note per signature and self-tested
only positive fixtures. A renamed note therefore left the lookup pointing at a
file that did not exist, and the negative path was never exercised.

## Change

- `--self-test` resolves every signature's `evidence` path from the repository
  root and prints `ok evidence paths: N/N`. A missing path prints
  `FAIL evidence path for <signature id>: <path> not found` and the self-test
  exits 1.
- The negative fixture is an unrelated loader log that must match no signature.
  It prints `ok negative`; a match would print the matching signature ids and
  exit 1.
- The self-test also runs a bounded `docs/evidence` scan and prints only the
  counts (`ok scan: ... files; matched: ...; ambiguous (2+): ...`). The `--scan`
  command output format is unchanged, with one row per signature id.
- The hardcoded signature paths, fixtures, and lookup output are unchanged.

## Self-test

```text
$ python tools/wall-lookup.py --self-test
ok evidence paths: 10/10
ok   run-214 removal: expected format-86-srv-detector, got ['format-86-srv-detector']
ok   run-1 import: expected d3d12-virtual-memory, got ['d3d12-virtual-memory']
ok   run-160 slot table: expected device-slot-57-graphics-pso, got ['device-slot-57-graphics-pso']
ok negative
ok scan: 280 files; matched: 13; ambiguous (2+): 4
self-test exit: 0
```

## Renamed evidence note

The cited note for `device-slot-86-stream` was renamed temporarily, the
self-test was run, and the note was renamed back in a `finally` block.

```text
$ Rename-Item -LiteralPath docs/evidence/2026-12-03/2026-12-03-native-pso86-written-stream.md -NewName '2026-12-03-native-pso86-written-stream.md.bak'
$ python tools/wall-lookup.py --self-test
FAIL evidence path for device-slot-86-stream: docs/evidence/2026-12-03/2026-12-03-native-pso86-written-stream.md not found
FAIL evidence paths: 9/10
ok   run-214 removal: expected format-86-srv-detector, got ['format-86-srv-detector']
ok   run-1 import: expected d3d12-virtual-memory, got ['d3d12-virtual-memory']
ok   run-160 slot table: expected device-slot-57-graphics-pso, got ['device-slot-57-graphics-pso']
ok negative
ok scan: 279 files; matched: 12; ambiguous (2+): 4

rename_exit=1
$ Rename-Item -LiteralPath docs/evidence/2026-12-03/2026-12-03-native-pso86-written-stream.md.bak -NewName '2026-12-03-native-pso86-written-stream.md'
restored=True
```

The only tracked modification after the revert was `tools/wall-lookup.py`; the
final tree does not rename or edit any cited evidence note.

## Negative fixture proof

A temporary copy of the script replaced the unrelated log with a log that
matches the existing `d3d12-virtual-memory` fixture. The negative check named
that signature and exited 1; the temporary copy was then removed.

```text
$ python <temp>/wall-lookup-negative-proof.py --self-test
FAIL negative: unrelated log matched ['d3d12-virtual-memory']
negative_mutant_exit=1
```

## Bounded scan

```text
$ python tools/wall-lookup.py --scan docs/evidence
scanned: 280 files; matched: 13; ambiguous (2+): 4
    4  device-slot-57-graphics-pso
    3  list-slot-44-not-pipeline
    2  query-heap-missing
    2  descriptor-heap-cap
    2  device-slot-86-stream
    2  device-slot-142-pipeline-setter
    2  format-86-srv-detector
    1  d3d12-virtual-memory
scan exit: 0
```

The summary is one line plus at most one row per hardcoded signature, so its
size is bounded by `len(SIGNATURES)` rather than by the number of evidence
files.

## Gates

```text
$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date
index exit: 0

$ C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
changed exit: 0
```

No title was launched, and no game data or cache was created.
