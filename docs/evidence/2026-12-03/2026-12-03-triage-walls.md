command: python3 tools/triage.test.py && python3 tools/triage.py /tmp/rt_f1/run.log && python3 tools/triage.py /tmp/rt_f2/run.log
date: 2026-12-03
host: WSL/Linux; Python 3 stdlib; synthetic loader logs; no title, no GPU
result: 9 tests pass. The MISSING-CALL fixture reports `verdict: E_NOTIMPL wall` and names both xg_xs symbols; the bare-hex BREAKPOINT fixture reports `verdict: assert-after-removal` and keeps `exception: rip=0x7ffe00001234 0x7ffe00001234`.

# triage MISSING-CALL and bare-hex BREAKPOINT (#401/#402)

The current loader emits `MISSING-CALL dll!symbol ...`; triage now treats it as a wall and prints it under `missing calls`. A `MISSING-CALL` with a non-E_NOTIMPL result gets `verdict: MISSING-CALL wall`.

`BREAKPOINT rip=...` no longer requires `module+0xoffset`; the bare-hex fallback from `boot::describe()` is retained as the module token and the verdict is still `assert-after-removal` after a removal.

```text
python3 tools/triage.test.py
Ran 9 tests ... OK

python3 tools/triage.py /tmp/rt_f1/run.log
missing calls:
  xg_xs.dll!XGSuggestSwizzleMode ... -> 0x80004001
  xg_xs.dll!XGCreateTextureComputer ... -> 0x80004001
verdict: E_NOTIMPL wall

python3 tools/triage.py /tmp/rt_f2/run.log
exception: rip=0x7ffe00001234 0x7ffe00001234
verdict: assert-after-removal
```
