command: python tools/wall-probe.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; capstone 5.0.7; pefile 2024.8.26; PowerShell 7.6.2; no GPU; no title
result: Direct `ff 15` calls through an IAT slot are counted once, the `ff 25` thunk count is unchanged, and a RIP-relative call outside the IAT is ignored.
title: Count direct IAT calls in wall-probe (#910, claim #915)

# Count direct IAT calls in wall-probe (#910, claim #915)

`tools/wall-probe.py` counted only `call rel32` instructions whose target was a
`jmp [rip+disp]` (`ff 25`) thunk. A direct `call qword ptr [rip+disp]` (`ff 15`)
through the IAT never entered `thunk_map`, and `call_sites` skipped every call
whose operand was not an immediate. A title compiled that way undercounted each
import.

## Fix

`thunk_map` now scans both the `ff 25` and `ff 15` RIP-relative forms and returns
jump-thunk and direct-call maps keyed by instruction RVA. `call_sites` enables
capstone detail, resolves a `call qword ptr [rip+disp]` operand to its absolute
target, and counts it only when the instruction is in the direct-call map and
the target is a known IAT entry. The immediate `call` path and the `ff 25` thunk
lookup are unchanged.

## Fixture

`tools/pe_test_fixture.py` gains `direct_iat=True` and
`write_direct_iat_pe_fixture`. The direct fixture writes two RIP-relative calls
in `.text`: one to `0x1080` (inside `.rdata`, outside the IAT) and one to the
IAT slot at `0x10c0`, then `ret`. The existing fixtures stay byte-for-byte the
same; only the new flag changes the `.text` bytes.

```text
0x2000: ff157af0ffff call qword ptr [rip - 0xf86]   -> 0x1080 (outside IAT)
0x2006: ff15b4f0ffff call qword ptr [rip - 0xf4c]   -> 0x10c0 (IAT)
0x200c: c3           ret
```

## Verification

```text
$ python tools/wall-probe.test.py -v
...
test_direct_iat_call_is_counted_once_and_non_iat_call_is_ignored ... ok
...
Ran 8 tests in 0.956s

OK
```

`wall-probe` on the direct fixture reports one call site for the import, even
though the fixture contains one call outside the IAT:

```text
== console imports by static call sites (top 5) ==
       1  ours    KERNEL32.dll!GetCurrentProcessId
```

The existing `ff 25` thunk fixture still reports the same count:

```text
$ python tools/wall-probe.py --exe ...\thunk\fixture.dll --hle ...\hle --top 5
== console imports by static call sites (top 5) ==
       1  ours    KERNEL32.dll!GetCurrentProcessId
```

Every test that consumes the shared fixture builder also passes:

```text
$ python tools/cli_utf8.test.py
Ran 7 tests in 0.444s
OK
$ python tools/hle-module-diff.test.py
Ran 6 tests in 0.511s
OK
$ python tools/pe_census.test.py
Ran 4 tests in 0.253s
OK
$ python tools/pe_exports.test.py
Ran 3 tests in 0.151s
OK
$ python tools/slot-scan.test.py
Ran 9 tests in 1.926s
OK
$ python tools/tls-boundary-check.test.py
Ran 4 tests in 0.546s
OK
```

The full Python tool gate also passes:

```text
$ python tools/tool-coverage.test.py
...
PASS     wall-probe.test.py: 8 test(s) in 1.04s
...
tool-coverage: 31 tool(s): 28 covered, 3 allowlisted; 23 Python test file(s) ran, 23 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Evidence gates:

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```
