# Typed-load lowered blob: host rejects it; validator and debug layer (2026-12-02, #77)

Two host probes and an offline validator pass. The host still returns
**`E_FAIL` (`0x80004005`)** on call #48 and the count stays at 48 PSOs. The debug
layer cannot be enabled on this machine, so the info-queue line is not
available; the offline validator did name one real bug, now fixed.

## Probe 1: 28,108-byte blob (before the GEP fix)

```text
SHADER-PROBE lowered=28108 original=38248
D3D12-PSO compute call #48 ... bytes=38248 blake3=5e68767498c57eb6
CPP-THROW com_error hr=0x80004005 image=D3D12Core.dll+0x2fb060
D3D12-PSO compute failed hr=0x80004005 ... blake3=5e68767498c57eb6 -> E_FAIL
```

No `SHADER-CONSOLE-ONLY` line: the pre-pass accepted the lowered bytes.

## Offline validator: the message we could get

The SDK's `dxc.exe -dumpbin` loads a bitcode module and runs the validator:

```text
dxc.exe -dumpbin shader-49-lowered.bin
error: Explicit load/store type does not match pointee type of pointer operand
dxc failed : error code 0x80004005.
```

That is a real bug in the writer's `gep`: it typed the result as
`pointer-to-source`, but LLVM's GEP result is the type reached by walking the
indices (the first indexes the pointer itself). A load/store through a
two-index GEP over `[2 x i32]` was therefore emitted with `[2 x i32]` as its
explicit type instead of `i32`, and the validator rejected it.

Fix (`crates/riptide-dxil-writer` + the reader's result type):

- `gep` walks the indices: array/vector → element, struct → field (constant
  index), pointer → pointee;
- `Gep` result = pointer to the walked type;
- test `gep_types_the_indexed_element_not_the_source` (the load through the GEP
  is `i32`, and the round-trip reads it back as `i32`).

After the fix the offline validator accepts the module:

```text
dxc.exe -dumpbin shader-49-lowered.bin   (28,104 bytes)   exit 0
```

## Probe 2: 28,104-byte blob (validator-clean)

```text
SHADER-PROBE lowered=28104 original=38248
D3D12-PSO compute call #48 ... blake3=5e68767498c57eb6
D3D12-PSO compute failed hr=0x80004005 ... -> E_FAIL
```

So the module passes DXIL validation but `CreateComputePipelineState` still
fails. The rejection is in the runtime/compiler path, not the module verifier.

## Info queue: unavailable on this machine

The loader now enables the D3D12 debug layer (`RIPTIDE_D3D12_DEBUG=1`), queries
`ID3D12InfoQueue` (slots 5/8 per `d3d12sdklayers.h`) and dumps the messages
stored since the failed call.

```text
D3D12-DEBUG unavailable hr=0x887a002d
D3D12-INFOQUEUE unavailable (debug layer not active)
```

`0x887A002D` is `DXGI_ERROR_SDK_COMPONENT_MISSING`: the optional **Graphics
Tools** capability is not installed, and adding it needs elevation
(`Get-WindowsCapability -Online` fails without admin). Two Agility SDK copies on
disk (Rockstar, Epic) were tried:

- copying `d3d12SDKLayers.dll` beside the runner still returns `0x887A002D`;
- opting into the Epic Agility core (1.611) with the documented
  `D3D12SDKVersion`/`D3D12SDKPath` exports (verified in the PE export table:
  version 611, path pointer to `.\D3D12\`) and deploying
  `D3D12Core.dll` + `d3d12SDKLayers.dll` + `dxil.dll` next to the runner still
  loads `C:\Windows\SYSTEM32\D3D12Core.dll`, so the layer is still absent.

The Agility opt-in is gated behind `RIPTIDE_AGILITY_SDK` at build time and is
inert by default. The debug-layer code is inert unless `RIPTIDE_D3D12_DEBUG=1`.

## Metadata comparison with the original

`dxc.exe -dumpbin` prints both modules' `!dx.*` graph. They are identical:

```text
!5 = !{!6, !9, !12, null}                  (resources)
!7 = !{i32 0, %"class.StructuredBuffer<D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC>"*
      undef, !"", i32 0, i32 0, i32 1, i32 12, i32 0, !8}
!8 = !{i32 1, i32 48}
!14 = !{void ()* @main, !"main", null, !5, !15}   (entry point)
```

The only difference is that the four unreachable TBAA nodes are not printed for
the lowered module: the console body attaches `!tbaa` to its loads/stores via a
`METADATA_ATTACHMENT` block this reader does not copy. TBAA is an optimization
hint and does not affect validation; the `!dx.*` resources and entry point are
byte-for-byte the same graph, and the console intrinsic is absent (pre-pass
passes, the declaration is dropped).

## Where that leaves it

The prime remaining suspect is the lowering's *operation*: the SRV's declared
class is `class.StructuredBuffer<D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC>` with
element stride 48, and `dx.op.bufferLoad.f32` is the typed-buffer load. The
runtime may reject a typed load on a structured-buffer handle. The structured
path is `rawBufferLoad` at a byte address (`index * stride + offset`) with a
mask, followed by the same field extraction.

Without the info-queue line this is still a hypothesis, so the next step needs
either the Graphics Tools debug layer (elevation) or a machine that has it, or
an explicit decision to try the `rawBufferLoad` lowering.


## Probe 3: structured lowering, validator-clean, still E_FAIL

`xbox.TypedLoad.i32` now lowers to the structured path (commit after this note):

- the SRV class is `StructuredBuffer<D3D12_RAYTRACING_GEOMETRY_TRIANGLES_DESC>`
  with stride 48 (`!{i32 1, i32 48}`);
- the call becomes `dx.op.rawBufferLoad.i32` (139, the console module's existing
  declaration, reused) at byte address `index * 48`, element offset 0, mask `i8 3`,
  alignment `i32 4` (the disassembly confirms the operand order:
  `RawBufferLoad(srv,index,elementOffset,mask,alignment)`);
- the four 16-bit fields are `extractvalue` (two dwords) -> `lshr` -> `and 0xFFFF`,
  rebuilt into `%dx.types.ResRet.i32` with `insertvalue`; the status is component 4.

Result:

```text
dxc.exe -dumpbin shader-49-lowered.bin -> exit 0   (28,024 bytes)
SHADER-PROBE lowered=28024 original=38248
D3D12-PSO compute call #48 ... blake3=5e68767498c57eb6
D3D12-PSO compute failed hr=0x80004005 -> E_FAIL
D3D12-PSO compute object=... (48 successful creations, call #48 absent)
```

So **both** reasoned lowerings are validator-clean and both are rejected by the
host with `E_FAIL`:

| lowering | offline validator | host |
| --- | --- | --- |
| `bufferLoad.f32` (68) + `*65535`/`fptoui` | pass | `0x80004005` |
| `rawBufferLoad.i32` (139) + 16-bit extraction | pass | `0x80004005` |

That makes the load operation unlikely to be the rejection by itself. The
re-emitted module differs from the console original in ways the validator does
not object to but the host may:

- every record is unabbreviated (the original uses abbreviated records);
- blocks are laid out in reverse postorder and empty latches are folded (the
  original keeps the compiler's order);
- function-local constants are merged into the module `CONSTANTS_BLOCK`;
- `METADATA_ATTACHMENT` is not copied, so the body's `!tbaa` hints are absent
  (the `!dx.*` resources/entry point are identical);
- the type table is re-interned in use order, not the console order.

This is now a re-emission problem, not a lowering problem. The documented
fallback is route (b): patch the original LLVM 3.7 module in place, preserving
everything the host already accepts. That needs a real in-place edit (the two
call sites need a byte-address multiply and extra extraction instructions), not
a repoint; the reader already provides the call/value map.


## Control: unchanged re-emission fails too

The converter gained a `Keep` mode (`lower_with(.., TypedLoadLowering::Keep)`): the
original module goes through the reader and the writer with **no lowering** ? the
`xbox.TypedLoad.i32` declaration and both calls stay. The probe path bypasses the
pre-pass for this explicit one-shot (logged as `SHADER-PROBE pre-pass bypassed
(control)`); the normal path still denies console-only intrinsics.

```text
mode=Keep
magic=42 43 C0 DE 21 0C   bytes=27864
triple="dxil-ms-xb2" values=21 constants=93 metadata=48 named=7
"main": blocks=275 insts=3218 calls=556 typed_loads=2
dxc -dumpbin -> exit 0
sha256=C5008DA57D1E8CDBCE9B980948A642E3032504315EA4282D0968F680DB85DCCE

SHADER-PROBE lowered=27864 original=38248
SHADER-PROBE pre-pass bypassed (control)
D3D12-PSO compute call #48 ... blake3=5e68767498c57eb6
D3D12-PSO compute failed hr=0x80004005 -> E_FAIL
48 PSO objects created
```

A validator-clean **unchanged** re-emission is rejected by the host. The writer's
re-emission is therefore sufficient to fail, without the lowering. This is exactly
what the control was for, and it is why route (b) ? patch the original bytes ? is
the next step.
