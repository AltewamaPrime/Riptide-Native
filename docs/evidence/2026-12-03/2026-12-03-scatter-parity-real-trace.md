# Scatter replay parity against the real XMem trace

Date: 2026-12-03. Issue #432. Read-only: no tool or loader changes.

The trace is the captured GTA6 boot trace, kept outside the repository:

- `C:\Users\Nix\Desktop\VIctory-research\traces\2026-12-02\xmem-boot.jsonl`
- 31,984,675 bytes
- SHA-256 `8F6A56027FF30C03446CC6A34903842CD54A1E664B15EECB2FE1F22DE8886430`

No game data, trace, events file, or transcript is copied into the repository.

## Commands

```sh
python tools/xmem_trace_to_events.py <trace> > <tmp>/events.txt
cargo run -q -p riptide-mem --example replay_xmem -- --budget low-memory --continue-on-error --transcript <tmp>/events.txt > <tmp>/transcript.txt
python tools/xmem-replay-parity.py --scatter <trace> <tmp>/transcript.txt
```

Conversion exited 0 with 37,142 events. Replay exited 0 with `failures: 0`.
The transcript is 22A904C161AD05125DA888974080F2E11CEE68B1DF58B33D485A8DA8D382AD07;
its scatter section starts at line 36,164 and contains exactly 909 lines.

## Result

```text
trace: 909 scatter calls (1 boot, 908 world); 75822 non-zero entries, 40793 zero/unmap entries
replay: 909 scatter calls (1 boot, 908 world); 75822 non-zero entries, 40793 zero/unmap entries
parity: 909 applied scatter calls
```

Exit 0. No divergence. The per-call order, repeated addresses, and zero/unmap
entries match.

## Negative control

Swapping the first two entries of the first scatter call in a temporary copy of
the transcript made the checker exit 1 and name the first divergent entry:

```text
scatter call 1 (seq=37 frame=0), entry 1: expected VA=0x500000000 trace-page=1277696; actual VA=0x500010000 trace-page=1277712
```

So the exit 0 is an order-sensitive match, not a count-only pass.

## Additional checks

- One-page parity against the same transcript: exit 0, `parity: 36146 applied one-page map rows`.
- `python tools/xmem-replay-parity.test.py`: exit 0, 11 tests.
- No tool bug was exposed, so no branch and no code change were made.
