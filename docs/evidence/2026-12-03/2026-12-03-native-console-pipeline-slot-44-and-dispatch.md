# Console pipeline slot 44 is a null clear; the host Dispatch is now wired

**Run 194, 2026-12-03.**

## The console list slots

Disassembling the title's console list wrappers gives the vtable offsets:

```text
+0x32321  call [rax+0x160]   slot 44  (list, pointer + index)  SetPipelineState wrapper
+0x3281a  call [rax+0x258]   slot 75  (list, byte index)
+0x328b8  call [rax+0x178]   slot 47
+0x32960  call [rax+0x180]   slot 48
+0x33311  call [rax+0x190]   slot 50
+0x33390  call [rax+0x230]   slot 70
```

The title's `SetPipelineState` wrapper calls console slot **44 (`0x160`)**;
the PC slot 25 is not called. The loader now maps `table[44] = list_pipeline`
and the handler fails by name when the PSO is not a registered host pipeline
(`native container not in the pack`) before any host call.

## Correction: the host Dispatch was a stub

The loader's `list_dispatch` returned `E_NOTIMPL` and **never called the host
`Dispatch`**. The earlier statement that the host Dispatch ran without a PSO
and removed the device was wrong. `list_dispatch` is now wired: it calls the
host `Dispatch` only with a bound compute PSO and fails by name otherwise.

## Run 194

```text
slot 44 calls: 69, every one pso=0x0
"pso=0x0 is not a registered host pipeline (native container not in the pack) -> E_NOTIMPL"
"Dispatch without a bound host pipeline (SetPipelineState missing) -> E_NOTIMPL"  (26)
presents=68  removed=1  draws=0
Game State: Game Init, Frame 0
```

Slot 44 carries a **null pipeline clear**, not the 54 compute PSOs. The
PSO-carrying binding is another console-only slot; the next candidate is
**slot 75 (`0x258`)**, whose wrapper passes a byte index (`rdx=bl`) into a
pipeline bank. Slots 47/48/50/70 remain unknown as well. The compute Dispatch
still does not run: no host PSO is bound; the removal persists from another
host command (the zero-clear target and its dependent state), not from a host
Dispatch.

## Next gate

Find the PSO-carrying console slot / the PSO bank: log the unknown-slot
arguments (slot 75 first) and resolve the bank index to the registered host
PSO. Then the compute `Dispatch` runs with the bound host PSO; the zero-clear
content deviation stays.

## Rules kept

- The zero host clear remains the named content deviation; no clear-value
  conversion or RT-flag drop.
- Identity, pack/profile, slot pin, allocator fix, flag-1 deviation, `#52`,
  colour twin, placed contents, `#344`, `#447` and the debug-layer gap
  unchanged.
- No draw or readback fabricated; `#88` stays open.
