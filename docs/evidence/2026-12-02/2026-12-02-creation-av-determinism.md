# Creation-path determinism and the `+0x19f4f58` initialiser

- Date: 2026-12-02
- Modes: 40 bounded real-device runs (`riptide-det-1..10`, `det2-1..10`, `det3-1..10`,
  `det4-1..10`), plus probe runs 52-55
- Current runner at the final reproduction:
  `sha256=ED2FD8F111A7FD50EB60764BA5861C5F791063AA49D8BEAD538FC81CBEE8C429` (probe build);
  the ten-run `det4` build is the same source with `RIPTIDE_TRACE_PROBES` unset.

## AV reproduction count

| batch | runs | AVs | asserts |
|---|---:|---:|---:|
| `riptide-det-1..10` (pre-call log on) | 10 | 0 | 10 |
| `riptide-det2-1..10` (stack logger) | 10 | 0 | 10 |
| `riptide-det3-1..10` (`RIPTIDE_VIEW_LOG=0`) | 10 | 0 | 10 |
| `riptide-det4-1..10` (probes off, view log off) | 10 | 0 | 10 |

**0 AVs in 40 runs** with the current code. The earlier runs 49/50 hit the AV; run 51 did
not. The prior failure is not reproducible after the pre-call `note_view`/`note_placed`
instrumentation. This is **not a claimed fix**: the AV is not named, and the
instrumentation may be hiding it by changing timing.

## The prior AV signature

Both run 49 and run 50 dumps resolve the first-chance destination to the **same fixed
runner RVA**:

```text
run 49: D3D12Core+0x22e00  write target 0x7ff70a9c6303 = run.exe+0xa6303
run 50: D3D12Core+0x22e00  write target 0x7ff720586303 = run.exe+0xa6303
```

The target is **not** the shadow start (`0x8e40000` / `0x1a360000`) and **not** the host
heap start (`0x232046c0000` / `0x27c83b80000`). It is a fixed address in the runner image
in both failures. The prime hypothesis - the host call receiving the shadow handle - is
therefore **not supported by the fault address**.

The ten successful placed calls show the opposite of the hypothesis:

```text
host_handle=0x25883b40220 shadow_start=0x114f0000 resource=0x257ca697f80
host_handle=0x22e04110220 shadow_start=0x1b500000 resource=0x22d4eaa82a0
...
host_handle=0x2c603e00220 shadow_start=0x2ce90000 resource=0x2c54e816fb0
```

Every `host_handle` is a distinct host-heap address, every `resource` is a live
`ResourceObject`, and `resource_host` is non-null. No shadow handle was passed.

## The `+0x19f4f58` initialiser: the object is ours

`RIPTIDE_TRACE_PROBES=1` installs one-shot `int3` probes at the return addresses inside
`sub_2478440`; each is restored on first hit. The probe run returned:

```text
BEHAVIOR vtable device=0x7ff60ee66dc0 heap=... resource=...
TRACE site d0 arg1 object=0x1ff4c4e1880 vtable=0x7ff60ee66dc0 ... r8=0x1 r9=0x1
TRACE site d0 arg2 ... r9=0x2
TRACE site d0 arg3 ... r9=0x3
TRACE site 40 object=0x1ff4c4e1880 vtable=0x7ff60ee66dc0 ...
TRACE virtual [rax+0xd0] arg1 rax=<out pointer>
TRACE virtual [rax+0xd0] arg2 rax=<out pointer>
TRACE virtual [rax+0xd0] arg3 rax=<out pointer>
TRACE virtual [rax+0x40] rax=0x0
TRACE assert check AL rax=0x0
```

The vtable is **`device_vtable()`** exactly. The object is **ours**, not a host object.
The calls are:

- slot 26 (`0xd0`) = `get_custom_heap_properties`, console ABI `(out, this, nodes, kind)`;
  kinds 1/2/3, each returns the out pointer. `D3D12-HEAP` logs confirm all three.
- slot 8 (`0x40`) = `create_command_queue`; it returns **`S_OK=0`**.
- the caller's `test al,al` sees **0** and hits `+0x19f4f58`.

The direct calls' returns were also logged: `0x431b77d` → `0xc2ab`, `0x431b708` →
`0xf7002e`, `0x431b70f` → `0`, `0x5f3fd80` → `0`, `0x5f3fcc0` → `0xdd2b00000`,
`0x5f40580` → `0xdd2b00000`. The three virtual heap queries returned the out pointer. The
final queue call returned 0.

The function's `test esi,esi; jns` treats 0 as success and **tail-jumps to 0x24787d1**;
that continuation eventually returns 0 to the caller. So the assert's false is **not**
the `S_OK` of the queue call alone; it is the tail continuation after it. The next probe
belongs at `0x24787d1`, not another descriptor path.

## What this rules in and out

- **Not the shadow content.** The assert operand is `AL` from our device initialiser; no
  descriptor bytes or format fields are compared. ADR 0018 stands.
- **Not a shadow handle in the placed call.** 40/40 runs passed distinct host handles and
  live resources; the prior AV target was a fixed runner RVA.
- **Our device object is the caller.** The title calls our `DeviceVTable`; the console
  heap-query ABI is correct, and the queue call returns `S_OK=0` where the initialiser's
  caller expects a non-zero `AL`. This is a behavioural mismatch in our device method or
  in the continuation, not a descriptor issue.

## Bind status

The bind copy has **not** started. No `ExecuteCommandLists`; 0 draws; 0 descriptors copied
at bind. #5 stays open.
