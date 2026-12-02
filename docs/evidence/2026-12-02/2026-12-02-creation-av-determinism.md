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


## Run 49/50 dump context: the host handle was correct

The minidump exception stream is the **first-chance AV**, not the later dump breakpoint.
From the run 49 dump's exception `ThreadContext`:

```text
RIP  D3D12Core+0x22e00   (and qword ptr [rsi], 0)
RSI  0x7ff70a9c6303      = run.exe+0xa6303  (write destination)
R9   0x232046c0220       = translated host handle
R15  0x232046c0220       = translated host handle
R12  0x8e40000           = shadow start
R13  0x232046c0000       = host_start
R8   0x669abff000        = view description
RDX  0x2313f3dd0a0       = host resource
```

The destination is a **stack local at `RSP+0xb8`**, a pointer into the runner's `.rdata`
at `run.exe+0xa6303`; it is not the shadow, not the host handle, and not a descriptor
handle. The placed call received the correct translated host handle. The prime
"shadow handle reached the host" hypothesis is **falsified by the fault context**.

## Pre-`7a9c817` reproduction: 0/10

A worktree at `e679f7b` (the last commit before the call-ring diagnostics) was built with
only a fault-time register dump, no call ring. It produced **0 AVs in 10 runs**, all
asserts. The 2/3 failure is not reproducible from that snapshot either, so the remaining
AV cannot be attributed from these runs.

## Continuation AV with the current probes

With `RIPTIDE_TRACE_PROBES=1`, run 56/58 hit a **different, deterministic** AV in the
`0x24787d1` continuation:

```text
rip = game_scarlett_master.exe+0x2478813   call qword ptr [rax+0x180]
rax = 0x7ff71d417dc0   = BEHAVIOR vtable device (our DeviceVTable)
info0=0 (read), info1=0x7ff6e9417f40
```

The slot `device_vtable + 0x180` contains a pointer whose **low 32 bits match the slot
address** (`0x...417f40`) but whose high half is another value; the target is **not in any
module**. This is a pointer-width/truncation signature in the device vtable/continuation,
not a descriptor handle and not the shadow. The probes are opt-in and one-shot; the AV
does not reproduce without them (0/50), so the probe path is a **diagnostic**, not a claim
that this is the shipped failure.

## PDB symbolization

`SymLoadModuleEx`/`SymFromAddr` could not symbolize the run 49/50 frames: the exact
run 49/50 runner binary and PDB were overwritten by later builds, and the pre-`7a9c817`
build does not reproduce the AV. The dump supplies the instruction, object, slot and
arguments; the frame **names** remain unrecovered. The stack still shows the port return
addresses (`run.exe+0x3b758` in run 58), but the current PDB does not match the dump's
build (dbghelp returns `ERROR_INVALID_PARAMETER`), so they are not named here.

## Bind status

The bind copy remains blocked: 0 draws, 0 executed binds, 0 descriptors copied at bind.


## Run 59: plain vtable read, no probes

The device vtable was dumped once at creation with a plain 8-byte read and no byte
patching. All 160 slots are non-null because the default stub (`device_missing_unknown`)
fills every unimplemented slot. Slot 48 is exactly our thunk:

```text
D3D12-VTABLE slot=48 value=0x... actual
D3D12-VTABLE slot48 expected=0x... actual=0x... match=true
```

In run 59 the runner base is `0x7ff77cef0000` and the slot value is
`0x7ff77cf1dcc0`, so slot 48 is **`run.exe+0x2dcc0`**, the `create_command_queue_x`
thunk. The probe-induced "low 32 bits match the slot" AV is therefore an artifact of the
one-shot `int3` instrumentation, not a vtable-construction bug. The pointer-width theory
is retired.

The vtable dump now prints a runner RVA (`run.exe+0x...`) for values inside the main
module, so future dumps name every slot without a PDB.

## Continuation semantics: slot 48 is an HRESULT

`0x24787d1` does **not** return `[rax+0x180]` directly. It calls slot 48 four times:

```text
0x2478813: call qword ptr [rax + 0x180]
0x2478819: mov ecx, eax
0x247881b: mov esi, eax
0x247881d: call 0x4e9b660
0x2478822: test esi, esi
0x2478824: jns 0x2478827
0x2478826: int3
```

The calls are `CreateCommandQueueX` (console description, IID, out) and their results
are checked with `jns` (HRESULT, non-negative succeeds). The translator's
`queue::create_x` returns `HRESULT`, so our `S_OK` return is the correct convention. The
continuation creates four queues, then continues; the final `AL=0`/assert is **later** in
the continuation, not the queue return. Changing slot 48 to a bool would be wrong.

## Runner/PDB preservation

The launcher now copies the exact `run.exe` and `run.pdb` into the cache beside every dump
and writes both SHA-256 files. Run 59's cache contains
`runner.exe`, `runner.pdb`, `runner-sha256.txt`, and `runner-pdb-sha256.txt`. The run 49/50
runner/PDB were lost to later builds; that is the process bug that prevented frame naming,
and it is fixed for future dumps.


## Run 60/61: queues, 0x4e9b660, and Device11

`0x4e9b660` is a pure **HRESULT helper**:

```text
mov esi, ecx
test ecx, ecx
js  error-path
mov eax, esi
ret
```

On success it returns the same HRESULT; it does not produce a tail value. The loop after
each `CreateCommandQueueX` does `mov esi,eax; call 0x4e9b660; test esi,esi; jns`, i.e. it
tests the queue HRESULT, not the helper's return.

The four `CreateCommandQueueX` calls now log their out handle and console key:

```text
out=... engine=1 queue=0 host=...
out=... engine=2 queue=0 host=...
out=... engine=3 queue=0 host=...
out=... engine=0 queue=1 host=...
```

All four are `kind=2 (COMPUTE)`, S_OK, with distinct out handles. `Queue.GetDesc` was
never called in the tail, so the missing console-desc storage was not the false either;
the console description is now stored on `QueueObject` anyway for future callers.

The tail then queries `ID3D12Device11` (`54ec77fa-1377-44e6-8c32-88fd5f44c84c`). Our
device now forwards that QI to the real host device and returns the host interface. The
`MISSING-D3D12 Device.QueryInterface` line is gone, but the assert at `+0x19f4f58`
remains. The false is therefore **later than the four queues and the Device11 QI**.

Classification so far: not a count/coverage failure of the four queues, not `0x4e9b660`,
not the Device11 feature QI. The remaining tail is a later feature/null check; it needs a
trace of the continuation after these calls.

The 160-slot vtable dump is now behind `RIPTIDE_VTABLE_DUMP=1`; normal runs (run 60/61)
are quiet.


## The two queue hypotheses, checked

**Engine -> kind.** The translator's `queue::create_x` copies `x.kind` into the host
`QueueDesc` and does not map `engine_or_pipe` to a kind. The title passes `kind=2`
(COMPUTE) for all four queues, including engine 0/queue 1, and our HLE does the same.
There is no translator evidence that engine 0 should be DIRECT here. The queue-kind
hypothesis is not supported.

**Device11 QI path.** The QI at `+0x2481cd3` belongs to a separate title function at
`+0x2481ca0`, not to the assert stack (`+0x19f4f54` <- `+0x580437e`). Forwarding the QI
to the host made the `MISSING-D3D12 Device.QueryInterface` line disappear, but the assert
remained. The QI path is real but is not the false.

**Later checks with probes.** One-shot probes at the continuation's later
`test eax,eax` checks re-triggered the slot-48 probe AV at `+0x2478813` before those
checks. The probes are not a valid trace for this tail; the probe AV is an instrumentation
artifact. The non-patching call ring records the queue creates now (`engine`, `queue`,
`out`, kind), but the remaining false is in title code after the HLE calls.

## Result: the false is `0x247934c`, and the host view slots were wrong by two

This section supersedes the earlier "the false is later" note. The false is named.

### The function and every path that returns `AL=0`

`.pdata` gives one function, `0x2478440..0x2479682`, with the shared epilogue
`0x24787a9` (`mov eax,esi; ret`) reached from both the early head and the
continuation. The caller is exact:

```text
0x19f4f4f: call 0x2478440
0x19f4f54: test al, al
0x19f4f56: jne  0x19f4f59
0x19f4f58: int3
```

Paths that leave zero (target `0x24787a7` is `xor esi,esi`; `0x24787a9` returns
`ESI`):

| site | condition | target |
|---|---|---|
| `0x24784de` | first create returns null | `0x24787a7` |
| `0x2478543` | second create returns null | `0x24787a7` |
| `0x24786d1` block | device create `jns` fails | release then `xor esi,esi` |
| `0x2478d24` | `test rsi,rsi` after `0x17f6a30` false | `0x24787a7` |
| `0x2478d40` | unconditional cleanup | `0x24787a7` |
| `0x2478dee` | `[rax+0x278]` `js` | `0x24787a7` |
| `0x2478e29` | `0x5c5ff00` returns false | `0x24787a7` |
| **`0x247934c`** | **`0x161cef0` returns false** | **`0x24787a9`, ESI=0 from `0x247932b`** |
| `0x247936d` | second `0x161cef0` returns false | `0x24787a7` |
| `0x247955f`/`0x247959b`/`0x24795d7`/`0x2479616` | `[rax+0x148]` `js` | `0x24787a7` |
| `0x2479657` | fifth `[rax+0x148]` `js` | `0x24787a9`, ESI=0 from `0x2479634` |

The selected path is `0x247934c`:

```text
0x247932b: xor  esi, esi
0x2479345: call 0x161cef0
0x247934a: test al, al
0x247934c: je   0x24787a9
```

### The callee that returned false

Run 63 (diagnostic, no code patch) logged the failing allocator with its caller:

```text
D3D12-ALLOCATOR request kind=0 (DIRECT) source=CreateCommandAllocator   from=game_scarlett_master.exe+0x161d0a3 thread=ThreadId(3)
D3D12-ALLOCATOR host create failed kind=0 hr=0x887a0005 reason=0x887a0001
```

`+0x161d0a3` is the return address after `call [rax+0x48]` at `+0x161d0a0`, inside the
82-byte helper `0x161d080`. On failure it returns 0 (`0x161d0ce: xor eax,eax`). The
array builder `0x161cef0` propagates 0 from its first call at `0x161cf73`; the title
calls it at `0x2479345`, and the `je` above returns `AL=0`.

`hr=0x887a0005` is `DXGI_ERROR_DEVICE_REMOVED`; the host reason is
`0x887a0001` = `DXGI_ERROR_INVALID_CALL`. The host device was removed by an invalid
call before the allocator, not by a title count or feature check.

### Root cause: the host view slots were off by two

`host_method(object, slot)` indexes `vtable[slot]`, and the host object is the raw PC
`ID3D12Device`. The console table and the PC table are the same order:

```text
17 CreateConstantBufferView
18 CreateShaderResourceView
19 CreateUnorderedAccessView
20 CreateRenderTargetView
21 CreateDepthStencilView
```

The HLE called the host at 15/16/17/18/19, i.e. `GetDescriptorHandleIncrementSize`,
`CreateRootSignature`, `CreateConstantBufferView`, `CreateShaderResourceView` and
`CreateUnorderedAccessView`. The placed SRV at `0x2478f85` therefore called
`CreateRootSignature` with a 16-byte view description and `blob_len = host_handle`, and
the UAV called `CreateConstantBufferView` with a null handle. The device was removed
with `DXGI_ERROR_INVALID_CALL`.

Fixed in `crates/riptide-loader/src/hle/d3d12_xs.rs`:

- CBV host slot 15 -> 17; SRV 16 -> 18; UAV 17 -> 19; RTV 18 -> 20; DSV 19 -> 21.
- Placed SRV 16 -> 18; placed UAV 17 -> 19.
- The comment claiming a two-slot console shift is corrected: both tables are PC order.

### Run 64: the named branch is gone

Run 64 (`riptide-live-64`) with the corrected slots:

- The four queues are unchanged: engines 1/2/3 queue 0, engine 0 queue 1.
- The placed SRV and UAV call host slots 18 and 19 (`D3D12-VIEW host fp=... slot=18/19`).
- The allocators succeed (DIRECT and the COMPUTE array, many `created` lines).
- The `0x19f4f58` assert is **gone**.
- The next breakpoint is `game_scarlett_master.exe+0x344196`, immediately after
  `MISSING-D3D12 Device.Unknown from game_scarlett_master.exe+0x344188`. That call is
  `call [rax+0xc8]` (slot 25, `GetResourceAllocationInfo`), unimplemented. The assert
  checks the returned size (`cmp dword [rsi+4],0`): the uninitialised output makes it
  fire. This is the next missing method, not a regression of the view contract.

The named false at `0x247934c` was therefore caused by a host vtable indexing error in
our HLE, not by a console-only capability and not by the title's queue or feature checks.

## Class fix: the named host slot table (run 65)

`d3d12_xs.rs` now carries `mod pc` with the real PC `ID3D12*` slots, derived from
`d3d12.h` 10.0.26100.0. The header's `#if defined(_MSC_VER)` / `#else` pairs for
`GetResourceAllocationInfo` and `GetCustomHeapProperties` are one slot each, not two.
Every `host_method` index now comes from that table; no numeric host index remains. The
fake host vtable in the tests uses the same named slots, and
`the_pc_device_slots_are_the_sdk_order` pins the constants.

The device map now trusted (own methods start at 7, after IUnknown and ID3D12Object):

```text
0 QueryInterface            1 AddRef                  2 Release
3 GetPrivateData            4 SetPrivateData          5 SetPrivateDataInterface
6 SetName                   7 GetNodeCount            8 CreateCommandQueue
9 CreateCommandAllocator   10 CreateGraphicsPipelineState
11 CreateComputePipelineState 12 CreateCommandList   13 CheckFeatureSupport
14 CreateDescriptorHeap     15 GetDescriptorHandleIncrementSize
16 CreateRootSignature      17 CreateConstantBufferView
18 CreateShaderResourceView 19 CreateUnorderedAccessView
20 CreateRenderTargetView   21 CreateDepthStencilView 22 CreateSampler
23 CopyDescriptors          24 CopyDescriptorsSimple   25 GetResourceAllocationInfo
26 GetCustomHeapProperties  27 CreateCommittedResource 28 CreateHeap
29 CreatePlacedResource     30 CreateReservedResource  31 CreateSharedHandle
32 OpenSharedHandle         33 OpenSharedHandleByName 34 MakeResident
35 Evict                    36 CreateFence            37 GetDeviceRemovedReason
38 GetCopyableFootprints    39 CreateQueryHeap        40 SetStablePowerState
41 CreateCommandSignature   42 GetResourceTiling       43 GetAdapterLuid
48 OpenExistingHeapFromAddress (ID3D12Device3)
81 OpenExistingHeapFromAddress1 (ID3D12Device13)
```

Other interfaces used: queue (Signal 14, Wait 15, TimestampFrequency 16, Desc 18),
fence (CompletedValue 8, SetEventOnCompletion 9, Signal 10), allocator (Reset 8),
list (Close 9, Reset 10), heap (Desc 8, CPU handle 9, GPU handle 10), resource
(Map 8, Unmap 9, Desc 10, GPU VA 11, HeapProperties 14).

## Descriptor equality (run 65)

`RIPTIDE_VIEW_EQUALITY=1` re-created the wrapper's descriptor at the same host handle
with the named PC slot and compared the 32 bytes the title's shadow holds with the bytes
the host writes directly:

```text
DESC-EQUALITY label=Device.CreatePlacedSRVX placed=true equal=true
shadow=0000001200000000ffffb702026c4f50000000800000e00a0000001200000000
direct=0000001200000000ffffb702026c4f50000000800000e00a0000001200000000

DESC-EQUALITY label=Device.CreateUnorderedAccessView placed=true equal=true
shadow=0000001200000000ffffb702026c4f50000000800000e00a0000000000000000
direct=0000001200000000ffffb702026c4f50000000800000e00a0000000000000000
```

Both are placed heaps (`shadow_start != host_start`), so the shadow comparison is real,
not an alias. On a mismatch the checker restores the wrapper's bytes to the host slot, so
the title's path is unchanged. Null views are zeroed and skipped.

## Console slot 25 (`+0xc8`)

The translator's console table has `f[25] = resource::allocation_info` (comment `0xc8`),
and its ABI is `(out, this, visible, count, descs) -> out`. Run 65's vtable dump shows the
mapping (`slot=25 value=0x7ff7b30029e0 at=run.exe+0x329e0`). The implementation returns the
real host allocation:

```text
D3D12-ALLOC size=33423360 alignment=65536 visible=1 count=1 from=+0x344188
```

`33,423,360` is below 4 GiB, so `cmp dword [rsi+4],0` at `0x344194` passes and the
`0x344196` assert is gone. The host slot is the same 25 but the argument order is
`(this, out, visible, count, descs)`; the two orders are not interchangeable.

## Next stop: console slot 127

Run 65 then stops at:

```text
MISSING-D3D12 Device.Unknown from game_scarlett_master.exe+0x193e1ba -> E_NOTIMPL
BREAKPOINT rip=... game_scarlett_master.exe+0xcc2834
```

`0x193e1b4: call [rax+0x3f8]` is console slot 127. The translator table has
`f[127] = resource::create_committed3` (`0x3f8`). The title checks the HRESULT with
`setns`; our missing shim returns `E_NOTIMPL`, and the title reaches its `+0xcc2834`
assert. That is the next method to implement; the PC host slot is Device10 slot 76, not
the console slot, and the ABI must be read from the translator's `create_committed3`
before the call.

## Console slot 127: `CreateCommittedResource3` (runs 66-67)

The translator's `resource::create_committed3` is a **committed** allocation, not a
placed one. Its first argument after `this` is `D3D12_HEAP_PROPERTIES`, not a title
address; it forwards to `create_committed` with COMMON because the translator does not
track barrier layouts. The console ABI is:

```text
(this, heap, heap_flags, desc, layout, clear, protected,
 castable_count, castable, iid, out) -> HRESULT
```

The PC method is `ID3D12Device10::CreateCommittedResource3`, slot 76. The host is QI'd
for `IID_ID3D12Device10` (`517f8718-aa66-49f9-b02b-a7ab89c06031`) first. If it is absent,
the call falls back to `CreateCommittedResource` (slot 27) with COMMON, counted as
`COMMITTED3_FALLBACKS` and named in the log. Run 67 had **no fallback line**, and both
calls returned `hr=0`; the Device10 QI succeeded.

The `desc` is the console 56-byte form; the host needs `D3D12_RESOURCE_DESC1` (72 bytes),
so the HLE appends a zero `D3D12_MIP_REGION` (the translator does not read the console
mip region either). The two back buffers are:

```text
D3D12-RESOURCE CreateCommittedResource3 heap_flags=0x8 layout=0x3 castable=0
dim=3 width=3840 height=2160 format=28 flags=0x300005 host=... gpu=0x0 hr=0x0
from=game_scarlett_master.exe+0x193e1ba
```

Run 66 exposed a second contract: the host writes a raw `ID3D12Resource` into the title's
`out`, and the title then passes that pointer to our device view methods. Our view code
expects a console `ResourceObject`, so it rejected the raw pointer:

```text
D3D12-VIEW Device.CreateShaderResourceView reject resource=... vtable=0x7ff90ffa89d0
expected=0x7ff664319390 host=0x2a795023
```

Run 67 wraps the host resource with `finish_resource` (the same console object
`CreatePlacedResourceX` hands out): the views are accepted and their descriptors pass the
equality check:

```text
DESC-EQUALITY label=Device.CreateShaderResourceView placed=true equal=true
shadow=0000e01c00000000200007001a0b0830ff0e42116f0800000000000300000000
direct=0000e01c00000000200007001a0b0830ff0e42116f0800000000000300000000
```

The two back buffers get an SRV, an RTV and a UAV each; all are created. The placed SRV
and UAV equality checks still pass.

## Next stop: the span assert at `0x247af2d`

After the second back buffer's views, run 67 stops at:

```text
BREAKPOINT rip=... game_scarlett_master.exe+0x247af2d
```

Function `0x247ad10` (called from `0x247942b` in the initialiser) ends with:

```text
0x247af14: mov rax, [rsp + 0x78]
0x247af19: sub rax, [rsp + 0x70]
0x247af1e: add rax, [rip + 0x516c0cb]
0x247af25: cmp rax, 0x1fffff
0x247af2b: jbe 0x247af2e
0x247af2d: int3
```

Earlier in the function it sets `[rsp+0x70]=0` and `[rsp+0x78]=0x4000000` or `0x5200000`
(64 or 82 MiB) and calls `0x5c8f990` with that range. The assert is a title-side span
check (`span + global <= 2 MiB`), not a D3D12 call: the HLE log has no missing method or
failed D3D12 call after the second back buffer. The next step is to name the range and
the global, then decide whether the HLE reservation/mapping is wrong. No resource or
descriptor change is justified from the current evidence.

## Run 68: the span check values, and why this is a memory-model question

The fault-time dump reads the exact values the assert used:

```text
BREAKPOINT span low=0x0 high=0x4000000 span=0x4000000 global=0x0
global_next=0x0 span_plus_global=0x4000000 limit=0x1fffff
```

The global at `game_scarlett_master.exe+0x75e6ff0` is **zero** at the assert. The range is the title's
constant `0..64 MiB` (`0x4000000`; `0x5200000` when the `0x75140` feature check is true).
The check is therefore `64 MiB <= 2 MiB`, and it fails on the range itself, not on a
nonzero base.

### Who touches the global

A capstone pass over the title `.text` found five direct references to `0x75e6ff0`:

```text
0x247af1e add  rax, qword ptr [global]   ; the assert
0x248d859 cmp  qword ptr [global], 0     ; shutdown
0x248d92b cmp  qword ptr [global], 0     ; shutdown
0x248d944 mov  qword ptr [global], 0     ; shutdown
0x248d98e cmp  qword ptr [global], rcx   ; callback dispatch
```

The only direct store is the shutdown's zeroing. There is **no direct nonzero store in
`.text`**; the global is read as a trace-session pointer by `0x248d810`, which unregisters
it, zeroes it, and then calls `0x247ad10`. The HLE's `D3D12ConfigureVirtualMemoryX`
returns `lowest`/`highest` in the config struct but does not write this static. At the
fault the trace session was never established, so the base stayed zero.

### What `0x5c8f990` is

It is not a reservation. It stores `(callback 0x56a2a60, range &[rsp+0x70], object)` in a
global list and jumps to `0x4deb500`; it does not modify the range. The range stays
`0..64 MiB`. The callback `0x56a2a60` is a deferred work item with its own bounds assert
at `0x56a2afd`.

`0x247ad10` is called from the initialiser at `0x247942b` and from the shutdown at
`0x248d94f`; its first call is `0x4de8620` (the per-thread trace object) and its feature
check `0x75140` decides 64 vs 82 MiB. This is the title's GPU trace/telemetry buffer
registration, not a D3D12 device method.

### First reading (superseded)

The first reading treated the 64/82 MiB span against a 2 MiB limit as a **VA/page-table
block model** question: `D3D12ConfigureVirtualMemoryX` returns host user space,
`XMemVirtualAlloc` reserves one `VirtualAlloc2` block, and the 2 MiB alignment is only a
host requirement for `PAGES_2M`. That reading is not supported by the ownership evidence
below; do not code a 2 MiB split from it.

### Module ownership, and the canary reading

`main_base()` in this loader is the **title** image, not the runner: the module list is
built as `[("game_scarlett_master.exe", main.base(), ...), ...]` (`examples/run.rs`), and
`run.exe` is not in `MODULES`. In run 68 the assert RIP is
`0x7ff8cc01af2d = game_scarlett_master.exe+0x247af2d`, so the title base is
`0x7ff8c9ba4000` and the global is at `0x7ff8d10fcff0`.

- Module: `game_scarlett_master.exe`
- Section: `.data` (RVA `0x67e2000`, virtual size `0x43ec398`; RVA `0x75e6ff0` is inside)
- File: the `.data` raw size ends at RVA `0x6e04e00`, so this word is **BSS**, zero at load

Static ownership scan of the whole `.text`:

- five direct references to the global: the assert load at `0x247af1e`, the shutdown
  comparisons at `0x248d859`/`0x248d92b`, the shutdown zero at `0x248d944`, and the
  callback compare at `0x248d98e`;
- **no** `lea` to the global anywhere (raw REX/LEA scan of all `.text`);
- **no** immediate `0x75e6ff0`/`0x14075e6ff0`, and **no** data pointer to it in the image;
- the only store is the shutdown zero.

The title image therefore cannot set the global nonzero: there is no direct store, no
address load and no data pointer to pass to a DLL. It is a runtime/loader-provided
**trace-session pointer**: on the console the session is established before this call and
the range is small; the 64/82 MiB constants are the **not-yet-configured** case, and
`span + global <= 2 MiB` is a **canary**, not a size policy.

### Import census and the QAPI providers

The full import list has no trace/telemetry entry point; the only `HC*` trace symbols are
libHttpClient's HTTP tracing. The title's missing QAPI providers are the GDK COM classes:
`XDisplayImpl`, `XThreadingImpl`, `XGameImpl`, `XSystemAnalyticsImpl`, `XSystemImpl`,
`XUserImpl`, `XPackageImpl`, `XNetworkingImpl`, `XPersistentLocalStorageImpl`. The only
analytics one, `XSystemAnalyticsImpl` (`b884675d-...`), is stubbed with `NOT_SUPPORTED`;
its method is `XSystemGetAnalyticsInfo` (OS/device diagnostics), not a trace session.

### Scope

The assertion is a canary for a missing **console loader/runtime trace session** (a boot
instrument like storage/input), not a 2 MiB page-table split and not a D3D12 resource or
descriptor issue. Do not change the memory model or the renderer for it. The next step is
to identify and provide the runtime session/fixup; if a runtime write watchpoint is used,
it is only to confirm that the title never writes the word itself.


## Follow-up scan: every loaded module, the translator, and the PE metadata

**Modules.** The title directory has 16 DLLs. The runner maps six:
`game_scarlett_master.exe`, `Bink2Scarlett.dll`, `XboxBvhBuilder.dll`,
`amd_fidelityfx_loader_xbox.dll`, `libHttpClient.GDK.dll`, `XCurl.dll`. `chad.dll`,
`xmem.dll`, `xg_xs.dll`, `XCRDAPI.dll`, `GameInput.dll`, `xapu.dll` and `AcpHal.dll` are
not in the title directory; their imports are XDsp/APU audio, XMem, DirectStorage and
GameInput, not trace.

**Reference scan.** All 16 sibling files and the executable were searched for the
little-endian immediate `0x75e6ff0`, the absolute `0x14075e6ff0` and the `.data`-relative
`0xdf4ff0`. There are **no hits**. No module forms the address, and the executable has no
`lea`, immediate or data pointer to it. The only trace-shaped imports are HTTP tracing:
`XCurl.dll` (ETW classic provider, `RegisterTraceGuidsW`/`TraceMessage`) and
`libHttpClient.GDK.dll` (`HCTrace*`), neither of which can reach the title BSS.

**Translator loader.** `victory-loader::prepare` patches only the file header, entry
point, import descriptor, bound-import directory, TLS callbacks and base relocations. It
does not patch title BSS or runtime pointers, and it has no reference to `0x75e6ff0`.
`victory-hle` implements the QAPI providers the title asks for: the task queue
(`073b7dcb`, `XTaskQueue*`), analytics (`b884675d`, `XSystemGetAnalyticsInfo`), game
events (`bbfbdcc7`, register/unregister/write_event), plus user/package/networking/
persistent storage. None writes the title BSS. The reference does not name a value.

**PE metadata.** The image has no load config and no base relocation at `0x75e6ff0`.
`.xbld` is GRDK edition text (`_xbld_edition_*`), `.retplne` is retpoline metadata and
`.voltbl` is volatile metadata; none is a BSS fixup table. `MicrosoftGame.Config`,
`appxmanifest.xml` and `microsoft_gameconfig.bin` (a registry hive) contain no trace or
session entry.

**Result.** The writer remains unidentified. The canary reading stands, but "console
loader only" is not proven: the console package/runtime loader, or a module not present in
the title directory, remains. The task queue is the likely boot instrument for the
callback path (`0x5c8f990` registration), but it does not write the BSS. Do not fabricate
a session object and do not split the memory model.


## Translator reference run (one bounded run, run 71)

One read-only translator run, build `victory-v082ours.exe`, profile `v082ours`, bounded
to 120 s with the game lock held and released in `finally`. The launcher path's lock
`C:\Users\Nix\Desktop\public-v082\tools\game.lock` does not exist; the actual lock is
`C:\Users\Nix\Desktop\VIctory-research\public-v082\tools\game.lock`, which was held.

Result: the title ran to **2048 presented frames** in ~69 s (draws 13,312, dispatches
1,024). The title base was `0x7ff8c9ba0000`. The translator's log has **no**
`0x247af2d`, `first-chance exception`, `breakpoint`, `int3` or crash line. The initialiser
completed and frames presented, so the trace registration path is behind it; the title does
not stop on the `0x247af2d` int3 under the translator.

The translator maps the cached image
`C:\Users\Nix\AppData\Local\victory\v082ours\cache\images\native-1440p-upscaler-quality-sdr\victory-image-b99f876b74d4a77f.dll`.
Its `.data` BSS at RVA `0x75e6ff0` is beyond the raw data and is zero; the translator's
`prepare` does not patch it. The global is therefore **zero** at the trace registration.
The `VICTORY_WATCH`/`VICTORY_CRASH_SAVE` diagnostics are not in this build (no `title+`
lines and no crash dump), so this is the mapped-image value, not a live watch read; the
title's frames with that zero are the evidence that the assert is non-fatal.

Answer to the three questions:

1. **Reaches `0x247ad10`:** yes, by the initialiser completing and frames presenting; the
   translator does not expose title-internal RVAs in its log, so this is the path evidence,
   not a call-site log.
2. **Global at `title_base + 0x75e6ff0`:** `0x0` (mapped cached image BSS; no patch).
3. **Earlier divergence:** none indicated. The `0x75140` feature check is not implicated by
   this run.

Branch: **reaches, zero** - the `int3` is a debug assert a working run does not stop on.
The next investigation is the title's handler/continuation and the port's VEH: should the
port resume at `0x247af2e` instead of halting? Do not create a session object; do not split
the memory model.


## VEH order experiment (run 72): the instrument is not the cause

`entry_fault` is the `SetUnhandledExceptionFilter` filter. For every exception it logs
`ENTRY FAULT` and returns `EXCEPTION_CONTINUE_SEARCH`; it never terminates.

`breakpoint_context` is the diagnostic VEH. For `STATUS_BREAKPOINT` it logs the context
and returns `EXCEPTION_CONTINUE_SEARCH`; for the other first-chance codes it logs and
also returns `EXCEPTION_CONTINUE_SEARCH`. It never terminates. Before run 72 it was
registered first (`AddVectoredExceptionHandler(1, ...)`).

Run 72 made the one-variable change: register it **last** (`0`, as the translator's
`report_crashes` does), keep the logging. The title still stopped at
`game_scarlett_master.exe+0x247af2d` with the same span:

```text
BREAKPOINT span low=0x0 high=0x4000000 span=0x4000000 global=0x0
span_plus_global=0x4000000 limit=0x1fffff
```

There was no `ENTRY FAULT` line, so the breakpoint never reached the unhandled filter:
the title's SEH/handler consumed it after our VEH, and the process exited. The
first-VEH interference hypothesis is **ruled out**: moving the diagnostic VEH last does
not let the title resume.

The translator's VEH is also last. Its run 71 log has **no** `0x247af2d`, `first-chance`
or `breakpoint` line. A VEH runs before SEH, so a reached `int3` would have been logged by
the translator's last VEH even if the title's SEH handled it. Since it was not logged,
the translator's title **does not execute the `int3`**. The cached image is stock at
`0x247af2d` (`cc`) and the `.data` BSS at `0x75e6ff0` is zero, so if the trace
registration were reached the check would fail and the `int3` would run. Therefore the
translator's title either **never reaches** the trace registration or its runtime global
was written nonzero by the translator's HLE; the cached-image/loader value is zero.

The port reaches the trace registration and the title's SEH consumes the assert but does
not resume. The remaining divergence is **earlier in the initialiser / HLE response**,
not the port's VEH and not the memory model. Do not blind-resume at `0x247af2e`; the
reference does not prove the assert is benign, it proves the working run does not reach it.

The next diagnostic must read the translator's runtime global and/or watch the trace
registration: a diagnostics build with `VICTORY_WATCH=0x75e6ff0` or a hardware watchpoint
on `title_base + 0x75e6ff0`/`0x247ad10`. That is a second translator run and needs approval.


## Static call-site answer and diagnostics run 73

**Static answer.** The only nonzero return of `sub_2478440` is `0x247967a: mov sil,1`
after `0x247942b`. Every early failure path returns zero: the first/second create `je
0x24787a7` (`xor esi,esi`), the third-create `js 0x24787a9` with `ESI=0` from
`0x247857c`, the device create failure `xor esi,esi`, the continuation false branches at
`0x2478d24`/`0x2478d40`/`0x2478dee`/`0x2478e29`/`0x247934c`/`0x247936d`, and the late
`0x2479657` with `ESI=0` from `0x2479634`. The trace call at `0x247942b` is therefore on
the **only success path**: a true return executes it. The pre-call checks are the
HLE-gated device/queue/fence/allocator/XMem successes; both our run and the translator
pass them. So the translator must execute `0x247942b`; its runtime global must be
nonzero, and the diagnostics watch was justified.

**Run 73** (diagnostics build `victory-attrib.exe`, `VICTORY_WATCH`, lock held, bounded
60 s, killed after ~31 fps):

```text
VIctory: title+0x75e6ff0 = 0x0
VIctory: title+0xa94390c = 0x0
VIctory: title+0xa9439a8 = 0x0
VIctory: title+0xa9439b0 = 0x0
VIctory: title+0xa94390c = 0x2
VIctory: title+0x75e6ff0 = 0x84010000
VIctory: title+0xa9439a8 = 0x191ec00
VIctory: title+0xa9439b0 = 0x191ed80
```

No `0x247af2d`, first-chance, breakpoint or crash line. The registration ran: the trace
count is 2, both array pointers are nonzero, and the global is **0x84010000**.

The naive check with `span=64 MiB` and `global=0x84010000` would still be far above
`0x1fffff`, so the assert cannot have been reached and passed; the post-`0x5c8f990`
registration path must be **asynchronous** and not return to the check. The translator
implements the QAPI task queue (`073b7dcb`, `XTaskQueue*`) in
`victory-hle/src/modules/xasync.rs`; our HLE returns `NOT_SUPPORTED` for that provider
(`MISSING-QAPI provider=073b7dcb` in run 72). The title's `0x5c8f990` tail-jumps into
`0x4deb500`; with the translator's task queue the registration/worker runs and the
caller does not reach the assert; with our stub the registration runs synchronously and
the caller reaches it.

**Offline pre-trace diff.** Device create, queues, fences, allocators, descriptor work and
early XMem all succeed in both runs; no failed pre-trace response differs. The task queue
provider is the named HLE difference. That is the divergence, not the port's VEH and not
the page table.

Next: implement/verify the QAPI task queue provider (`XThreadingImpl`/`XTaskQueue*`) from
the translator's `xasync.rs`, then check that the trace registration sets the global and
the assert is not reached. Do not blind-resume, do not fake a session, do not split the
memory model.


## QAPI task queue provider and run 74

The `073b7dcb` provider is now implemented from the translator's
`victory-hle/src/modules/xasync.rs` as a real queue/XAsync object: static provider
object, `QueryApiImpl` dispatch for `(073b7dcb, 073b7dcb)`, the queue/port/worker and
manual-dispatch completion rules, delayed callbacks, terminate, monitors and process
queue. Every implemented provider method has a `SignatureClaim`; the method-name table is
checked against `bind::claim`; the ported tests and new dispatch/claim tests bring
`cargo test -p riptide-loader` to 98 passed, clippy clean.

Native run 74 (`RIPTIDE_TRACE_WATCH=1`, `RIPTIDE_VIEW_EQUALITY=1`, real device, lock
held) watched the trace words:

```text
TRACE-WATCH title+0x75e6ff0=0x0 count=0 array0=0x0 array1=0x0
TRACE-WATCH title+0x75e6ff0=0x0 count=2 array0=0xd0191ec00 array1=0xd0191ed80
BREAKPOINT rip=0x... game_scarlett_master.exe+0x247af2d
```

The registration is now asynchronous: count 2 and both array pointers are nonzero. The
global is **0x0**, not the translator's `0x84010000`; the arrays differ too
(`0xd0191ec00`/`0xd0191ed80` vs `0x191ec00`/`0x191ed80`). `+0x247af2d` is still reached.

Recorded, not forced. The task queue provider is necessary but not sufficient: the trace
buffer base/callback completion (or a title allocation at `0x84010000`) is still missing.
No fake session, no 2 MiB split, no renderer change.


## Runs 76/77: the 0x10000 allocation is not the trace base

Run 76 (`RIPTIDE_HOOK_TRACE=1`, `RIPTIDE_QUEUE_TRACE=1`, `RIPTIDE_XMEM_TRACE=1`,
`RIPTIDE_VIEW_EQUALITY=1`, real device, lock held, cache
`C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-76`) hooked the title's
deferred-filter registration and filter body with software `int3` breakpoints.

```text
HOOK installed filter-register,filter at ...+0x5c8f990 / ...+0x56a2a60
XMEM-VIRTUAL request base=0x0 size=0x10000 kind=0x20401000 flags=0x283 protect=0x42404 thread=ThreadId(4) from=game_scarlett_master.exe+0x24786be
XMEM-VIRTUAL result request base=0x0 size=0x10000 -> 0xdd2b00000 ... thread=ThreadId(4)
HOOK filter-register rip=...+0x5c8f990 tid=4888 rcx=0x898 rdx=...+0x56a2a60 r8=0xd9819ff760
TRACE-WATCH title+0x75e6ff0=0x0 count=2 array0=0xd0191ec00 array1=0xd0191ed80
BREAKPOINT span low=0x0 high=0x4000000 span=0x4000000 global=0x0 span_plus_global=0x4000000 limit=0x1fffff
```

No `HOOK filter` line: `0x56a2a60` is registered but never called. No `GUARD first` and no
`GUARD-UNWATCHED` line: no guard-page violation occurs. The only non-breakpoint exception
is `DBG_PRINTEXCEPTION_C` (`0x40010006`). The `0x10000` result `0xdd2b00000` is stored at
`title+0x75e7020`/`0x75e7028`, not at `0x75e6ff0`.

Static writer proof: `0x75e6ff0` is written only by `0x56a2aca` inside `0x56a2a60`
(`[0x75e6ff0] = rax`, then `[r8] = rcx` moves the commit cursor); the only other store is
the shutdown zero at `0x248d944`.

Run 77 (same flags, cache `...\riptide-live-77`) added `XMemAlloc` call logging and the
hook-found line. `XMEM-ALLOC-CALL` never appears: the title does not call `XMemAlloc` on
this path in our run. The `0x10000` XMem line is unchanged.

### Translator run 73 comparison

The translator's own XMem log has the **same** `0x10000` allocation:

```text
title memory asked for as protection 0x42404, kind 0x203000, flags 0x283: 1 times, 0 MB, last 0xdd2b00000+0x10000
```

At 15:36:12.352847 it logs `xmem allocation hooks found=true`; at 15:36:12.353038 it logs
`victory_gpu::copystat: a block of ours of 64 MB or more made: ... mb=64`; then the watch
prints `title+0x75e6ff0 = 0x84010000`, `0xa9439a8 = 0x191ec00`,
`0xa9439b0 = 0x191ed80`.

Therefore `0x84010000` is the base of a **64 MiB host block made by the GPU side**, not the
`0x10000` XMem allocation. Our port makes no such 64 MiB host block in the trace path before
the assert, so the deferred filter never runs and the span stays 64 MiB.

This corrects ADR 0021's "the title image cannot set it nonzero": the writer is the deferred
trace callback, and the base it stores is the 64 MiB GPU-side block. It also means the
assert is gated by the trace region's commit cursor, not directly by the global.

No fake value, no 2 MiB split, no renderer change. The next instrument is the 64 MiB host
shadow for the trace resource and the callback dispatch, not another XMem placement run.
