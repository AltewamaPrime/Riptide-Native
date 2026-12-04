command: python3 tools/wall-probe.test.py && python3 tools/slot-scan.test.py && python3 tools/tls-boundary-check.test.py
date: 2026-12-04
host: WSL/Linux; Python 3.14.7 venv with pefile 2024.8.26 and capstone 5.0.7; no GPU; no title
result: The shared PE fixture now carries .text/.pdata and the IAT thunk; 8 new assertions cover wall-probe, slot-scan, and all four tls-boundary-check outcomes.
title: Synthetic PE fixtures for the tool tests (#573)

# Synthetic PE fixtures for the tool tests (#573)

`tools/pe_test_fixture.py` now writes three sections: `.rdata` with the import and
exports, `.text` with an `FF 25` IAT thunk, a direct call to it, `call [rax+0x1c8]`,
and the x64 TLS load pattern, and `.pdata` with one `RUNTIME_FUNCTION`. Capstone is
pinned in `tools/requirements-ci.txt`.

```text
$ python3 tools/wall-probe.test.py
----------------------------------------------------------------------
Ran 2 tests in 0.114s

OK
$ python3 tools/slot-scan.test.py
----------------------------------------------------------------------
Ran 2 tests in 0.109s

OK
$ python3 tools/tls-boundary-check.test.py
----------------------------------------------------------------------
Ran 4 tests in 0.199s

OK
$ for test in tools/*.test.py; do python3 "$test" || exit 1; done
20 files, loop_exit=0
```

The TLS test puts a fake `objdump` on `PATH` and asserts four outcomes: a decoded
instruction start passes (exit 0), a hit between instruction starts fails (exit 1), a
`.text` without the pattern reports `no TLS load pattern hits found` (exit 2), and a
section list without `.text` reports `objdump did not report a .text section` (exit 2).
The existing `pe_census`, `pe_exports`, and `hle-module-diff` tests stay green on the
extended fixture.
