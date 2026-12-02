# 0018: Shadow content contract - host-format descriptors, copy on bind

- Status: accepted (2026-12-02, after run 51)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0017 (virtual descriptor heap), `docs/evidence/2026-12-02/2026-12-02-loader-live-51.md`

## Context

ADR 0017 fixes the shadow at **10,485,760 bytes / 327,680 slots** and rejects the virtual
tail heap by measurement. It leaves one architectural fork:

- **Console-format shadow.** The title's shadow holds the console descriptor bytes; the
  bind path translates console -> host for every named descriptor. This changes the copy
  cost and the null encoding.
- **Host-format shadow.** The host writes its real descriptor into the shadow at creation;
  the bind path copies the 32-byte host descriptor to the shader-visible host heap. The
  shadow is a CPU mirror of host descriptors, not a console image.

The generic assert at `game_scarlett_master.exe+0x19f4f58` was the trigger to decide,
because the title could be validating descriptor bytes.

## Evidence

Run 51 reached the assert with no first-chance fault and no failed D3D12 call. The
breakpoint report showed:

- **23 recorded D3D12 calls, all `hr=0x0`**, ending with a placed SRV of the 174 MiB
  buffer at `0x148f0000` and a UAV. No call returned an error.
- The last view (UAV at `0x13df0240`) had **zeroed** 32-byte shadow and host slots;
  `DESC-NULL-WRITTEN=10`. The null views are zeroed, not runtime-encoded.
- The assert site is:

```text
0x19f4f4f: call 0x2478440
0x19f4f54: test al, al
0x19f4f56: jne  0x19f4f59
0x19f4f58: int3
```

The immediate operands are **`AL`**, the boolean return of `sub_2478440`, and the
`int3`. There is **no descriptor pointer, handle, byte or format field** at the assert
site. `sub_2478440` is a **D3D12 initialiser**:

```text
0x24785b7: call 0x5f3fd80
0x2478635: call 0x55dea0c
0x24786b9: call 0x5f3fcc0
0x24786dc: call 0x5f40580
0x247870d: call [rax+0xd0]  (r9d=1)
0x2478731: call [rax+0xd0]  (r9d=2)
0x2478758: call [rax+0xd0]  (r9d=3)
0x247878a: call [rax+0x40]
0x247878f: mov esi, eax
```

It builds a `0x20004`/`0x100000` structure, calls three virtual methods with heap-type
arguments `1, 2, 3`, then returns the result of `[rax+0x40]`. The assert tests that
routine's low byte. This is a device/heap initialisation path, not a descriptor byte or
format comparison.

The one-shot probes identify the callee: the vtable is **our `device_vtable()`**. Slot
26 is our `get_custom_heap_properties` (console ABI `out, this, nodes, kind`; kinds 1/2/3
return the out pointer), and slot 8 is our `create_command_queue`, which returns
`S_OK=0`. The caller's `test al, al` sees 0; the function's `jns` treats that as success
and tail-jumps to `0x24787d1`, whose continuation returns 0. The false is in our device
behaviour/continuation, not in a host-object or descriptor-format check.

## Decision

1. **The shadow holds host-format descriptors.** A view creation that needs the runtime
   lets the host write the real descriptor into the host heap at the identity index and
   copies those 32 bytes to the shadow. A null view writes a zeroed 32-byte slot and is
   counted as `DESC-NULL-WRITTEN`; it is a named deviation, not a claimed runtime null
   encoding.
2. **No console -> host translation at bind, yet.** The assert site does not read
   descriptor bytes, and every preceding D3D12 call succeeded. The immediate mismatch is a
   behavioural/subsystem state check, not a format comparison. The bind path copies the
   live 32-byte host descriptor; it does not re-encode.
3. **The fork stays open only on new evidence.** If a later assert or validation names a
   descriptor byte/format operand, or `sub_2478440` is shown to read the shadow, the
   console-format shadow becomes the candidate and the bind translation cost must be
   measured before it is adopted.

## Cost

- **32 bytes per named descriptor** at bind, identity index, no translation.
- Null views cost 32 zeroed bytes and one counted event; no host call.
- The console-format alternative would add a per-descriptor encoding step and a different
  null encoding; it is not taken on the current evidence.

## Risks and revisit triggers

- The failing call **inside** `sub_2478440` is not yet named. It is a title-side D3D12
  initialiser (device/heap construction) and its direct calls bypass the HLE. Revisit the
  shadow contract only if that routine is shown to read descriptor bytes or format fields;
  the assert site itself does not.
- The creation-time host call is **not named**: runs 49/50 hit a first-chance write AV in
  `D3D12Core+0x22e00` at the placed-SRV call, but **0 of 50** current/pre-`7a9c817` runs
  hit it. The run 49 dump's fault context is explicit: `R9/R15=0x232046c0220` (translated
  host handle), `R12=0x8e40000` (shadow start), `R13=0x232046c0000` (host_start); the
  destination is a stack local at `RSP+0xb8` pointing at `run.exe+0xa6303` in `.rdata`,
  not the shadow or host handle. The prime shadow-handle hypothesis is **falsified**.
  The bind copy stays gated until the creation path is deterministic and named.
- Run 59 read `device_vtable + 0x180` with a plain 8-byte read and no patching: slot 48 is
  exactly `create_command_queue_x` (`run.exe+0x2dcc0`, expected == actual). The
  probe-induced AV's "low 32 bits match the slot" signature is therefore an artifact of
  the one-shot `int3` instrumentation, not a vtable-construction bug. The pointer-width
  theory is retired.
- The continuation's slot-48 calls are `CreateCommandQueueX` and are checked with `jns`
  (HRESULT). The translator's `queue::create_x` returns `HRESULT`; our `S_OK` is correct.
  The continuation does not return that result directly; the final `AL=0`/assert is later
  in the continuation. No return-value change is justified from this evidence.
- The four queues (engines 1/2/3 queue 0, engine 0 queue 1) are created with distinct out
  handles. `0x4e9b660` is an HRESULT pass-through, not a tail value. The tail's Device11
  QI now succeeds from the real host device, but the assert remains. The false is later
  than the queues and the QI; it is not a queue-count/null check on these four.
- The translator's `queue::create_x` copies `x.kind` and does not map engine to kind; the
  title passes `kind=2` for all four, including engine 0/queue 1. The queue-kind
  hypothesis is not supported. The Device11 QI lives in a separate title function
  (`+0x2481ca0`), not in the assert stack; it is real but not the false. One-shot probes
  after the queues re-trigger the slot-48 probe AV, so the later tail needs a
  non-patching trace.
- A bind that reads a zeroed `DESC-NULL-WRITTEN` slot and complains is the named revisit
  point for the null encoding.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-51.md` (call history, last view bytes,
  assert disassembly)
- `docs/evidence/2026-12-02/2026-12-02-loader-live-34.md` (shadow measurement)
- ADR 0017 (capacity and tail measurement)
