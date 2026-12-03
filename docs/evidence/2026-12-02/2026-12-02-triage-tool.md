command: python3 tools/triage.test.py && python3 tools/triage.py docs/evidence/2026-12-02/2026-12-02-triage-redacted.log
date: 2026-12-03
host: WSL Kali Linux; Python 3 stdlib; redacted synthetic loader log, no game data
result: six synthetic tests pass; the redacted log produces a one-page report with first removal, calls before it, non-zero HRESULT counts, exception and verdict assert-after-removal.

# Loader-log triage (#321)

`tools/triage.py` reads the existing loader line shapes and prints one compact report.
It never invents a missing section: each absent section prints `not present`; `--json`
emits the same structure.

## Redacted run

```text
run: devices=1 queues=1
  PSO objects=1 failed=0 rebuilds=0
  stream: not present
first removal: line=7 label=Device.CreateConstantBufferView reason=0x887a0001
  calls before:
    #1 Device.CreateRootSignature 0x00000000
    #2 Device.CreateConstantBufferView 0x00000000
    #3 Device.CreateRootSignature 0x887a0005
last calls:
  #1 Device.CreateRootSignature 0x00000000
  #2 Device.CreateConstantBufferView 0x00000000
  #3 Device.CreateRootSignature 0x887a0005
  #4 Device.CreateRootSignature 0x887a0005
non-zero HRESULTs:
  Device.CreateRootSignature 0x887a0005 x2
exception: rip=0x7ffe00001234 game.exe+0x1234
verdict: assert-after-removal
```

## Tests

```text
python3 tools/triage.test.py
Ran 6 tests ... OK
```

Cases: clean 53-PSO/stream log, E_NOTIMPL wall, device-removed-then-assert, a log
with every optional section absent, non-zero HRESULT deduplication, and JSON
serialisation.

## Verdict rules

1. `assert-after-removal` when a `DEVICE-REMOVED first=true` line precedes a
   `BREAKPOINT`;
2. `E_NOTIMPL wall` when a `MISSING-D3D12 ... E_NOTIMPL` or a behavior
   `hr=0x80004001` is present;
3. `clean-stop` when neither removal nor exception exists and at least one PSO object
   was created;
4. `unknown` otherwise.

The tool does not reorder calls across threads; it uses file order and reports the
line number of the first removal.

## Scope

`tools/triage.py` and its synthetic test/redacted fixture only. No loader, renderer,
GPU, title or game data.
