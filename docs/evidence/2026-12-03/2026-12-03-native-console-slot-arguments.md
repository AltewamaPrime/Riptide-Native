# Console slot arguments: 75 is a descriptor heap, 47/70 point at title wrappers

**Runs 195-196, 2026-12-03.**

## The argument probes (run 195)

With per-slot probes for the console-only list slots:

```text
slot 75  this=<list> a=0x0 b=0x1d6438dd870 c=0x1d582400000 …  from +0x32820
slot 47  this=<list> a=0x0 b=0x1d558c06480 c=0x0            …  from +0x328be
slot 50  this=<list> a=0x1 b=<stack> c=0x0                  …  from +0x33317
slot 48  this=<list> a=0x0 b=0x1 c=<stack>                  …  from +0x32966
slot 70  this=<list> a=0x0/1 b=0x1d558c06480 c=0x0          …  from +0x33396
```

- **Slot 75** carries a descriptor **heap pointer and base** (`b`/`c`), with
  the byte index `a=0`; it is a heap binding, not a pipeline bank or PSO.
- **Slots 47/70** carry a stable title pointer (`b`) with `a=0/1`; the
  candidate bank. The reference's list vtable maps only the PC slot 25
  (`leonida-gpu/src/list.rs:2842`); slots 47/70/75 are console-only, with no
  reference bank to compare.
- Slots 48/50 carry stack pointers/flags.

## The bank entries are not host PSOs

Reading the title pointer's first words at the valid calls gave title pointers
(`0x211f3ce0e70`, `0x211f3ce63c0`, …) and **no registered host PSO**
(`host_pso_at=[]`). The title's bank entries are its console PSO wrappers, not
the keys of the loader's host-PSO map. The read was nevertheless unsafe: some
slot 47/70 calls pass a non-pointer, and run 196 faulted **in the loader**
(`run.exe+0x4d4b1`, `0xc0000005`) at 4 presents. The unsafe read is removed;
the safe argument probes remain.

## State

Run 195 (argument probes only): `presents=68`, `removed=1`, `draws=0`,
Game Init/Frame 0; the zero-clear content deviation stays. The host `Dispatch`
is wired and fails by name without a bound PSO (26 in run 194); the compute does
not run.

## Next gate

Resolve the title's console PSO wrapper to the host PSO through the loader's own
registration (`create_compute_pipeline_state_x` / `register_pso` key and the
wrapper's host-PSO field), not by reading an arbitrary title pointer. Then bind
the slot 47/70 entry (the wrapper) to the registered host PSO and re-check
`GetDeviceRemovedReason`; if the removal persists, name the next host command.

## Rules kept

- No blind read; the probes log arguments only.
- The zero host clear remains the named content deviation; no clear-value
  conversion or RT-flag drop.
- Identity, pack/profile, slot pin, allocator fix, flag-1 deviation, `#52`,
  colour twin, placed contents, `#344`, `#447` and the debug-layer gap
  unchanged.
- No draw or readback fabricated; `#88` stays open.
