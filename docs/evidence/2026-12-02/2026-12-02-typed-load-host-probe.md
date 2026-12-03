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


## Route (b): in-place patch of the original module

`riptide-dxil::patch_typed_load` walks the original bitstream with positions and
rewrites only the console declaration and two constants. The console typed load
is a single 4-parameter `ResRet.i32` declaration ? the *same* signature as
`dx.op.bufferLoad.i32` (opcode 68, handle, index, offset) ? so no function-body
record changes and no value IDs move.

What changed in the 24,804-byte file:

```text
value symbol table, value 6:
  "xbox.TypedLoad.i32" (18 chars) -> "dx.op.bufferLoad.i32" (20 chars)
  (the block stays 104 words; the +12 bits fit its padding)
constants (function-local, bit records at 20263..20303):
  id 74: 138 -> 68    (sign-rotated 0x114 -> 0x88, same VBR width)
  id 75: 65  -> 0     (0x82 0x01 -> 0x80 0x00, padded VBR keeps 16 bits)
changed 32-bit words:
  570..607  (byte 0x08E8..0x097C) the shifted value symbol table
  633..634  (byte 0x09E4..0x09E8) the two INTEGER constants
```

```text
original sha256 FC67AC0E0408D52D7A634A13EC778E429B9223FE58C1EE3FE32A540F3E4F2A6C
patched  sha256 467E97DB1F5EC0B47EDBF56C3BE5EB0D8A4E173A03212014A29D39148417E0C6
size 24804 -> 24804
dxc -dumpbin -> exit 0
%57 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %2, i32 %56, i32 0)
%96 = call %dx.types.ResRet.i32 @dx.op.bufferLoad.i32(i32 68, %dx.types.Handle %2, i32 %95, i32 0)
```

Route (b) also gained a unit test for the padded VBR (a shorter value must not
move the stream).

## Host: still E_FAIL

```text
SHADER-PROBE lowered=24804 original=38248
D3D12-PSO compute call #48 ... blake3=5e68767498c57eb6
D3D12-PSO compute failed hr=0x80004005 -> E_FAIL
48 PSO objects created
```

(The run used the pre-scoping bypass; the patched module has no `xbox.*` name, so
the normal pre-pass would also pass. The bypass now needs
`RIPTIDE_SHADER_PROBE_ALLOW_CONSOLE=1`.)

## What this rules out

The host rejects a module that is byte-identical to the console original except
for the declaration name and two constants. Together with the unchanged
re-emission control that also fails, this rules out:

- the writer's re-emission as the *only* cause (a near-byte-identical module
  fails too);
- the `xbox.TypedLoad.i32` name / opcode 138 / format 65 alone;
- the two lowering candidates (both validator-clean, both rejected).

The failure is now at the level of the shader/PSO as the host compiles it, not
the module text we changed. Remaining suspects: the PSO creation context the
loader passes for this call (root signature/flags/PSO desc), or a console-only
construct the DXIL validator does not reject but the host's shader compiler
does. Per the instruction, stop here and record instead of guessing further.


## PSO-context investigation: the original container aborts the host reader

### (1) The original 38,248-byte container, unchanged

`RIPTIDE_SHADER_PROBE` was pointed at the extracted original container
(`shader-49.bin`, 38,248 B, the same bytes call #48 receives) with
`RIPTIDE_SHADER_PROBE_ALLOW_CONSOLE=1`, so call #48 got its own container back,
unchanged.

```text
D3D12-PSO compute call #48 ... bytes=38248 magic=[44, 58, 42, 43] blake3=5e68767498c57eb6
SHADER-PROBE lowered=38248 original=38248
SHADER-PROBE pre-pass bypassed (control)
Program aborted due to an unhandled Error:
Invalid record (Producer: 'LLVM7.0.1' Reader: 'LLVM 7.0.1')
48 PSO objects created; no dump (DUMPS removed=0)
```

The host's LLVM 7.0.1 **cannot read the original module's records**. This is the
long-standing abort the pre-pass was added for. The original 49th shader is not
host-consumable at all; no in-place patch that keeps its encoding can save it.

### (2) PSO context, accepted call #1 vs call #48

```text
                    call #1 (accepted)          call #48 (rejected)
container bytes     7,876                       38,248
magic               DXBC                        DXBC
root signature     0x1563ce79150               0x1562a201140
node mask           0                           0
flags               0x0                         0x0
cached PSO          null / 0                    null / 0
length % 4          0 (7,876)                   0 (38,248)
triple              dxil-ms-xb2                 dxil-ms-xb2
!dx.version         1.5                         1.5
!dx.shaderModel     "cs", 6, 5                 "cs", 6, 5
!dx.valver          (same module shape)         (same module shape)
```

Call #47 shares call #48's root signature (`0x1562a201140`) and is accepted, so
the root signature is not the cause. The shader model (cs 6.5) and DXIL version
(1.5) are the same as an accepted shader, so a host-unsupported shader model is
not the cause. Node mask, flags, cached-PSO field and 4-byte alignment are
identical. The difference is the module the host's LLVM reads.

### Consequence

Per the decision rule: the original fails, so **do not build the insertion
editor**. The 49th shader needs to be made host-consumable from the lifted IR
(recompile / re-emit at a supported form), not patched in its original encoding.

Caveat recorded for that path: the probe replaces the whole `cs` blob, which is
a **DXBC container**; the earlier lowered probes passed raw DXIL bitcode
(`BC C0 DE`), not a container. The container path is what the title uses and
what aborts here. A future probe of a recompiled module should be wrapped in the
container, not passed as a bare bitcode stream.


## Container splice experiments

The probe replaces the whole `cs` blob, which is a DXBC container. Two containers
were built from the original 38,248-byte file; every part except `DXIL` is
byte-identical.

### (a) In-place patched bitcode (24,804 B, same size)

The DXIL part is: header (112 B), 8-byte wrapper (`10 00 00 00 e4 60 00 00`), the
bitcode at part offset 120 (file offset 4,028), then `xbop`. Same size, so only the
bitcode bytes move:

```text
shader-49-container-a.bin  size 38248  sha256 8BD5C5535EAD26B51801D4F07508096DAD69E7C1A85E2DEF2666F794444C05FD
bitcode range 4028..28832 replaced
only 152 bytes differ (6309..6564); digest field left as-is (798a9efc...)
```

The pre-pass still finds `xbox.TypedLoad.i32` **in the container's STAT part**,
which is a second, 3,284-byte metadata-only module with the same declarations
(main is a proto there). With `RIPTIDE_SHADER_PROBE_ALLOW_CONSOLE=1`:

```text
SHADER-PROBE lowered=38248 original=38248
D3D12-PSO compute failed hr=0x80070057 -> E_INVALIDARG
48 PSO objects
```

### (b) Writer's unchanged re-emission (27,864 B)

```text
shader-49-container-b.bin  size 41308  sha256 5735A7C1F273FB8CAAD13444F80B61212D1EE439ACB307921EF49A55BEA3EE0F
DXIL part 34340 -> 37400; bitcode length 24804 -> 27864 (header + wrapper)
XDAT program size 24828 -> 27888; xbop offset 24924 -> 27984 (magic "xbop" verified)
container size 38248 -> 41308
```

```text
SHADER-PROBE lowered=41308 original=38248
D3D12-PSO compute failed hr=0x80070057 -> E_INVALIDARG
48 PSO objects
```

### Outcome

Both container variants fail, and with a different HRESULT than raw bitcode
(`E_INVALIDARG` instead of `E_FAIL`). Per the matrix, the next step is the offline
recompile of the lifted IR, not a module/container patch.

Two caveats recorded: the container's stored digest is not any standard hash of
the original bytes (MD5/SHA over plausible ranges does not match), so it and the
`HASH` part were left untouched; and the STAT part still declares
`xbox.TypedLoad.i32`, which a container-level cleanup would also have to rename.


## Second round: accepted part shape, STAT, writer emission in a container

### What an accepted DXIL part looks like

Call #1 (7,876 B) and the other accepted containers have the **same** DXIL part
shape as #48:

```text
part DXIL size 5100
header words 50065 4fb 4458494c("DXIL") 105 70 f18
bitcode magic at part+120 (after 112-byte header + 8-byte wrapper)
"xbop" present in the part
```

So the 8-byte wrapper and `xbop` trailer are **not** an anomaly; pure-bitcode was
not rebuilt because the premise does not hold.

### STAT is not the gate

The STAT part is a second, metadata-only module (`main` is a proto) and carried
`xbox.TypedLoad.i32`. `patch_typed_load` renames it at the same 3,284 bytes.

```text
A1 patched DXIL + patched STAT   size 38248  sha256 57cd3163010c7b38f939bc3b55bfe1dcf0e8d20337504644e7ee14af576baf0c
   pre-pass passes (no ALLOW_CONSOLE)  -> E_INVALIDARG 0x80070057
A2 patched DXIL, STAT removed     size 34928  sha256 3a0b097ac51a5be26b00dd10a0d5790df067b7bc860e3a2fd29fe43f2df68612
   -> E_INVALIDARG 0x80070057
```

The host does not need STAT for this PSO, and STAT?s console name is not the
rejection.

### The writer-lowered emission in a container

The correction is recorded: the earlier (b) kept `xbox.TypedLoad.i32`, so it did
not test a host-valid writer emission. This container does: the lowered
`rawBufferLoad.i32` module (28,024 B, `dxc -dumpbin` clean) in the normal DXIL
part (34,340 -> 37,560, XDAT/xbop shifted), patched STAT.

```text
W1 size 41468  sha256 7e7aa3a6ead32033f23efdacd426901a8ae4cd80443ee77dc72b37f15befc823
   -> E_INVALIDARG 0x80070057
```

### Conclusion

A validator-clean writer emission, in the accepted part shape, with a consistent
or absent STAT, is still rejected. Per the matrix, the next step is the offline,
one-time AOT recompile of the lifted IR (console IR -> host DXIL -> container ->
probe). The digest/HASH and PSV0 parts were left as-is; a recompiled module will
need the same container treatment.


## DXC control and the part-shape diff

### The control: a DXC `cs_6_0` is accepted at call #48

`dxc -T cs_6_0 -E main` on a trivial compute shader produced a 2,052-byte DXBC
container (7 parts: SFI0, ISG1, OSG1, PSV0, STAT, HASH, DXIL; DXIL part is a
16-byte header + 8-byte wrapper + an 864-byte bitcode, no XDAT/xbop). Submitted
unchanged at call #48:

```text
SHADER-PROBE lowered=2052 original=38248
D3D12-PSO compute object=0x24b791580b0 root=0x24aa6b148c0 ... bytes=38248
```

**Accepted.** This is a path probe, not 49 real PSOs: 48 title PSOs + 1 DXC
stand-in proving call #48 accepts a DXC-shaped container. The PSO context, root
signature and container path are fine.

### Part-shape diff

Accepted console DXIL parts and DXC's differ:

```text
console part:  112-byte header (XDAT entries) + 8-byte wrapper + bitcode + xbop
DXC part:       16-byte header                  + 8-byte wrapper + bitcode
DXC header:    50060  de  "DXIL"  100  10  <bitcode length>
console header:50065 2189 "DXIL"  105  70  <bitcode length> + XDAT
```

`PSV0` and `HASH` are present in DXC's container but not required for the
experiment below.

### Container variants (corrected layout)

Earlier A4/A5 had the wrapper duplicated (bitcode at 32, not 24); the corrected
parts put the bitcode at 24.

```text
A3  patched module, console shape, PSV0 + HASH dropped   38028 B  181577f0?
    -> E_INVALIDARG 0x80070057
A4b patched module, DXC-shaped 16-byte-header part       28516 B  19942d23?
    -> E_FAIL 0x80004005
A5b writer rawBufferLoad module, same DXC-shaped part    31736 B  0980c0eb?
    -> E_FAIL 0x80004005
```

Dropping `PSV0`/`HASH` changes nothing, and the console XDAT/xbop shape is what
turns the failure into `E_INVALIDARG`; with a DXC-shaped part the host compiles
the module and returns `E_FAIL`, even though both modules are `dxc -dumpbin`
clean.

### Conclusion

The host, PSO context and container are validated by the DXC control; the wall is
**our module content** when compiled at this call. The recompile slice is
warranted, and the output must use the DXC-shaped DXIL part (16-byte header +
wrapper + bitcode) with DXC-consistent PSV0/HASH or none.

## Writer-side panics: `try_call`/`try_write`

`lower_with` now calls `try_call`/`try_write` and maps `WriteError` into the
converter's error (named `Error::Writer`), closing the writer half of the
robustness issue. 29 reader tests, 8 writer tests, clippy clean.


## Metadata diff and the C1/C2/C3 matrix

### Metadata diff: DXC 864-byte module vs our A5b

```text
DXC   triple dxil-ms-dx  !dx.version [1,0]  !dx.valver [1,8]  shaderModel [cs,6,0]
      entryPoints [main, "main", null, null, [i32 4, [1,1,1]]]   (numthreads)
      no !dx.resources, no dx.op declarations (main only, 1 instruction)
ours  triple dxil-ms-xb2 !dx.version [1,5]  !dx.valver [1,8]  shaderModel [cs,6,5]
      entryPoints with the shader-attributes node and 3 resource ranges
      20 function declarations (xbox.* + dx.op.*), one body
```

### Matrix (accepted DXC container as the base)

```text
C1  patched module, DXC parts, DXC header (6.0/1.0)     25992 B  533158de?  E_INVALIDARG
C2  C1 with PSV0/STAT/HASH dropped                      24932 B  0d0564d7?  E_INVALIDARG
C3  C2 with the dx-triple writer module                 28152 B  4bb8f142?  E_INVALIDARG
C2c patched module, minimal parts, 6.5/1.5 header       24932 B  6cf92d7a?  E_FAIL
C3c dx-triple writer module, same shape                 28152 B  367a20fc?  E_FAIL
```

C1?C3 kept the DXC header?s program/DXIL version (6.0/1.0) while carrying a
6.5/1.5 module; that is the `E_INVALIDARG`. With a module-consistent 6.5/1.5
header and the minimal DXC-shaped parts (SFI0, ISG1, OSG1, DXIL), the host
compiles both the patched and the writer-lowered module and returns `E_FAIL`.
The `dxil-ms-dx` triple alone (C3c) does not change that.

### Conclusion

The container and PSO context are cleared by the DXC control; the header version
must match the module; the triple is not the wall. The remaining difference is
the module content itself (entry-point/resources metadata and the declaration
set). The recompile slice is justified: an offline, one-time module shaped like
the DXC reference (host triple, entry point, valver/SM, resources) in DXC-shaped
parts. New API for the experiments: `lower_target` accepts explicit target
strings; `examples/lower` reads `RIPTIDE_DXIL_TRIPLE`/`RIPTIDE_DXIL_LAYOUT`.


## Reference: a DXC `cs_6_5` module for the exact operation is accepted

HLSL (`stride48-ref.hlsl`): `StructuredBuffer<Elem>` with 48-byte elements,
`src.Load(id.x, status).a.xy` (two dwords at the element), four 16-bit
extractions, `CheckAccessFullyMapped(status)`, store to a UAV. Compiled with the
SDK's DXC:

```text
stride48-cs_6_5.dxbc  3508 B  parts SFI0 ISG1 OSG1 PSV0 STAT HASH DXIL
DXIL part             1556 B  24-byte header (50065 185 "DXIL" 105 10 5fc) + wrapper + 1532-byte bitcode
stride48-cs_6_0.dxbc  3492 B  same shape, header 50060 ... 100
```

Submitted at call #48:

```text
SHADER-PROBE lowered=3508 original=38248
D3D12-PSO compute object=0x15cf916b720 ... -> accepted
```

**Path probe: 48 real PSOs + 1 stand-in**, never 49 real PSOs. The operation
(structured stride 48, two dwords, four 16-bit fields, status) and shader model
6.5 are host-consumable.

### Reference module

```text
triple dxil-ms-dx   !dx.version 1.5   !dx.valver 1.8   shaderModel cs 6.5
declarations: main + dx.op.threadId.i32 + dx.op.rawBufferLoad.i32
              + dx.op.checkAccessFullyMapped.i32 + dx.op.rawBufferStore.i32
              + dx.op.createHandle
resources: SRV format 12 stride 48; UAV format 12 stride 16
entry point: main, null signature, numthreads !{1,1,1}, attrs {null, 4112, 4, ...}
declarations are exactly what the body uses (6 functions total)
```

### Diff against our writer emission (A5b / C3c)

```text
                     DXC reference                 ours
triple               dxil-ms-dx                    xb2 (dx in C3c; still E_FAIL)
size                 1532 B                        28024 B
declarations         6                             20, incl. console xbox.*
resources            SRV 12/48, UAV 12/16          SRV 12/48, 2 UAV 11/0, CBV 76
entry-point attrs    {null, 4112, 4, [1,1,1]}      {0, 9437200, 4, [1024,1,1]}
```

The reference proves the container shape, triple, DXIL version, shader model and
the raw-buffer operation; the remaining differences are in our module's
declaration set, resource metadata and entry-point attributes. The next writer
increment is to make those match the reference (declare only what the body uses,
reference-shaped resources and entry-point attributes).

### Container invariant (keep in the record)

The DXIL part's program/DXIL header words must match the module: C1-C3 carried a
6.0/1.0 header with a 6.5/1.5 module and produced `E_INVALIDARG` **before the
module was compiled**; the same modules with a 6.5/1.5 header (C2c/C3c) reached
the compiler and returned `E_FAIL`.


## Widened reference: the real interface is rejected at call #48

The reference was rebuilt with the caller's real interface, operation unchanged:

```hlsl
StructuredBuffer<Elem> src : register(t12);       // 48-byte elements
RWStructuredBuffer<int4> dst0 : register(u11);
RWStructuredBuffer<int4> dst1 : register(u12);
cbuffer Params : register(b76) { uint4 p; };
[numthreads(1024, 1, 1)]
```

```text
stride48-wide-cs_6_5.dxbc  3968 B  DXIL part 1776 (24-byte header + 1752-byte bitcode)
bitcode: dxil-ms-dx, DXIL 1.5, cs 6.5
resources: SRV bind 12 stride 48 | UAVs bind 11 and 12 stride 16 | CBV bind 76 format 16
entry point: main, numthreads [1024,1,1], attributes {null, 4112, 4, ...}
SHADER-PROBE lowered=3968 original=38248
D3D12-PSO compute failed hr=0x80070057  -> E_INVALIDARG
48 real PSOs (the earlier narrow reference remains the one accepted stand-in)
```

Per the rule: the **interface is the wall** at call #48. The trivial and narrow DXC
references (no resources / SRV t0 + UAV u0, numthreads [1,1,1]) are accepted; the real
interface (t12/u11/u12/b76, 1024 threads) is rejected before compilation.

### The bind nuance

The console module?s own `!dx.resources` records the same resources at **bind 0**
(SRV 0/12/48, UAVs 0 and 1/12, CBV 0/76, space 0). DXC maps the HLSL registers
t12/u11/u12/b76 to binds 12/11/12/76. The narrow reference that passed used
binds 0/0, so the root signature at call #48 appears to accept the console?s
0-based DXIL binds, not the source register numbers. This is recorded as the
decision point: either the interface (as specified by the registers) is the wall,
or the DXC reference should carry the console?s DXIL bind numbers (0/0/1/0) with
the same resource shapes and 1024 threads. No register was changed in the run
above.


## The contract: root signature dump + 0-based reference accepted

### Root signature at call #48

The loader now records the host-serialized root signature blob at
`CreateRootSignature` and, with `RIPTIDE_ROOT_SIG_DUMP=1`, prints the
`D3D12_ROOT_SIGNATURE_DESC` for the 49th hash. At call #48:

```text
ROOT-SIG-DUMP object=0x20326f68830 params=4 samplers=0 flags=0x0
ROOT-SIG-DUMP param0 constants visibility=ALL reg=0 space=0 count=19
ROOT-SIG-DUMP param1 UAV       visibility=ALL reg=0 space=0
ROOT-SIG-DUMP param2 UAV       visibility=ALL reg=1 space=0
ROOT-SIG-DUMP param3 SRV       visibility=ALL reg=0 space=0
```

The contract is the console?s 0-based numbering, **not** `t12/u11/u12/b76`:
root constants b0 (19 dwords), root UAVs u0 and u1, root SRV t0, space 0,
visibility ALL, no static samplers, flags 0.

### The 0-based reference is accepted

The DXC reference was recompiled with the console numbering (SRV t0/stride 48,
UAVs u0/u1, CBV b0, numthreads [1024,1,1], same operation):

```text
stride48-bind0-cs_6_5.dxbc  3940 B
SHADER-PROBE lowered=3940 original=38248
D3D12-PSO compute object=0x203f961ea40 root=0x20326f68830 ... -> accepted
PSO_CREATED=49   (48 real PSOs + 1 stand-in)
```

So the interface is cleared **with the console bind numbers**, and the earlier
`E_INVALIDARG` was the source-register numbering (t12/u11/u12/b76) not matching
the root signature. Our emission already carries the 0-based binds.

The remaining difference is module **encoding only**: entry-point attributes and
the declaration set. The container invariant still holds (part header version
must match the module).


## Category A/B: entry-point flags and declaration set

### Bit decode (DXIL spec, Shader Flags)

`!dx.entryPoints` attributes are tag/value pairs: tag 0 = `kDxilShaderFlagsTag`
(i64 bitmask), tag 4 = `kDxilNumThreadsTag` (i32,i32,i32).

```text
ours      0x900010 = bit 4  Raw/Structured buffers
                   + bit 20 64-bit integers
                   + bit 23 native low-precision (16-bit) types
reference 0x1010   = bit 4  Raw/Structured buffers
                   + bit 12 Tiled resources (CheckAccessFullyMapped)
```

Guard: bit 4 (the shader uses raw/structured buffers) and bit 20 (i64 types
present) are semantic and kept. Bit 23 is set by `-enable-16bit-types`; this
module has no i16/half *types* (the `Integer(16)` hits are i32 constant values),
so bit 23 is the only non-semantic bit. Bit 12 is a reference capability (its
CheckAccessFullyMapped), not needed here and not added.

### A: clear bit 23 only -> E_FAIL

```text
flags 0x900010 -> 0x100010 (1,048,592), triple dxil-ms-dx, minimal parts,
module-consistent 6.5/1.5 header; 28,152 B container, bitcode 28,024 (sha256 3d7b9fa0...)
-> D3D12-PSO compute failed hr=0x80004005 (E_FAIL), 48 real PSOs
```

### B: declaration set -> nothing to remove

The body calls **all 19 declarations** (they are the console intrinsics the
shader exercises, all on the host allow list). The B pass (`used_functions`)
therefore drops nothing; the module is identical to A. The reference's six
declarations are a smaller *shader*, not a dead-declaration delta. The 20 -> 6
target is not applicable without changing the work.

### Remaining delta

After the interface (contract dump + bind-0 reference) and A (non-semantic flags)
and B (declarations), the differences from the reference are the body itself
(this shader uses console intrinsics the 48 accepted shaders also use) and the
resource formats (raw UAVs 11/0 and CBV 76 vs the reference's structured UAV
12/16 and CBV 16). A and B alone do not move the host from E_FAIL.


## Probe 1: our resource entries (exact)

```text
!dx.resources =
  SRV : [0, undef, "", space 0, bind 0, flags 1, format 12, 0, !{1,48}]
  UAV0: [0, undef, "", space 0, bind 0, flags 1, format 11, 0, 0, 0, null]
  UAV1: [1, undef, "", space 0, bind 1, flags 1, format 11, 0, 0, 0, null]
  CBV : [0, undef, "", space 0, bind 0, flags 1, format 76, null]
```

Binds are **0/0/1/0, space 0**, exactly the root-signature contract; `76` is the
CBV format, not a bind. No structural renumbering needed.

## Probe 2: round-trip the accepted reference through our writer

The accepted bind-0 reference (`stride48-bind0-cs_6_5.dxbc`, 1,736-byte bitcode)
was parsed and re-emitted unchanged (`Keep`, triple dxil-ms-dx):

```text
re-emitted bitcode   1888 B (unabbreviated writer output)
container (same 7 parts, DXIL part size word fixed 0x1B8 -> 0x1DE)  4092 B
  sha256 961f6c54f9ebd50a94cb032b49130490218746b634fc1ea46695114be2f24756 -> E_INVALIDARG
container (minimal SFI0 ISG1 OSG1 DXIL)                             2016 B
  sha256 0e0c6d5fc47841e96fe3f4499b32a07fb6eb921f833200a163b97065ce9aba5c -> E_INVALIDARG
dxc -dumpbin reference:     exit 0
dxc -dumpbin re-emission:   exit 0
metadata diff: identical except zero fields encoded as i32 Null in DXC and
               Integer(0) in our writer (semantically 0)
```

DXC's DXIL part header word1 is the part size in 4-byte words
(`(24+bitcode)/4`): 0x1B8 for the reference, 0x1DE for our re-emission. Even with
that fixed, both the full and the minimal containers return `E_INVALIDARG`.

### Verdict: not a clean writer verdict

The full container carries the **original** `HASH`/`PSV0`/`STAT` parts, which are
stale for the re-emitted bytes; the minimal container drops them, and the host
also rejects that (the runtime appears to want those parts). `dxc` accepts the
re-emitted module and its metadata is semantically identical, so the
`E_INVALIDARG` is at container/part validation, not the module verifier. The
writer's encoding is therefore **neither exonerated nor proven**; the next
confound is generating DXC-consistent `HASH`/`PSV0`/`STAT` parts for a re-emitted
module (or preserving the original bitstream). Per the rule, stop here and record
rather than try another numbering.

Counts at that point: 48 real title PSOs + 1 accepted stand-in (the bind-0 DXC
reference, a path probe). The section below supersedes the verdict.

## Correction: the DXBC digest and PSV0 were the wall; the 49th PSO is created

The round-trip verdict above is superseded. Every rebuilt container carried the
reference's **DXBC header digest** (`bytes[4..20]`) while its contents changed,
and the host validates that digest. Separately, every probe without a **PSV0**
part returned `E_FAIL`; the PSV0 is required at this call. With both fixed, the
writer's re-emission is accepted, and then the title's own lowered 49th module
is accepted.

### The six DXIL part-header words (verified)

`fix-l2-min-psv0-reemit.dxbc` (2,204 B):

| word | value | meaning |
|---|---|---|
| 0 | `0x00050065` | ProgramVersion: type 5 (compute), shader model `0x65` (6.5) |
| 1 | `0x000001DE` | part size in 4-byte words: 478 x 4 = 1,912 = 24 + 1,888 |
| 2 | `"DXIL"` | part magic |
| 3 | `0x00000105` | DXIL version 1.5 |
| 4 | `0x10` | bitcode offset field, as DXC writes it |
| 5 | `0x00000760` | bitcode size 1,888 |

```text
cargo run -p riptide-dxbc --example show -- fix-l2-min-psv0-reemit.dxbc
size=2204 version=(1, 0) program=0x50065 dxil=0x105 bitcode=316..2204
part DXIL header=284 data=292..2204
```

The parser reports part length 1,912 = 24 + bitcode length (1,888); no part
header word was stale.

### The digest is DXC's retail hash, not MD5

The host checks the container digest. Probes on the accepted container:

| container | digest | call #48 |
|---|---|---|
| `stride48-bind0-cs_6_5.dxbc` untouched | `ffafbeeb...` | object created (49) |
| same, `digest[0] ^= 0xFF` | `00afbeeb...` | `E_INVALIDARG` (48) |
| same, digest zeroed | `0000...` | `E_INVALIDARG` (48) |

The digest is DXC's `ComputeHashRetail` over `container[20..]`
(`DirectXShaderCompiler/lib/DxilHash/DxilHash.cpp`; port at
`crates/riptide-dxbc/src/checksum.rs:5`, verified by
`crates/riptide-dxbc/src/lib.rs:241`). It is a modified MD5: the final block
puts the bit length first (`x[0] = len << 3`) and sets
`x[15] = 1 | (len << 1)`, so a standard MD5/SHA of the same range does not
match. `crates/riptide-dxbc/src/repack.rs:46` already writes this digest on
repack; the ad-hoc probe builder did not.

```text
cargo run -p riptide-dxbc --example checksum -- stride48-bind0-cs_6_5.dxbc
  checksum ok digest=[ff,af,be,eb,56,16,3f,64,8a,c9,83,78,50,77,ef,af]
cargo run ... -- fix-l2-min-psv0-reemit.dxbc
  checksum ok digest=[dc,f3,6b,65,05,04,45,79,70,5c,36,25,8e,73,d0,51]
```

`fix-c4-full-orig.dxbc` (full rebuild from DXC's original bitcode) is
**byte-identical** to the accepted container (sha256 `16a7113d...`) and has the
same digest. Report order observed: a module/part failure returns `E_FAIL` and
the digest is not reached; a compilable module with a stale digest returns
`E_INVALIDARG`. That is why the first ladder and the minimal control with DXC's
own module all returned `E_INVALIDARG`.

### The corrected ladder (fresh digest on every container)

| rung | parts | module | size | digest | call #48 |
|---|---|---|---|---|---|
| L1 | SFI0 ISG1 OSG1 DXIL | re-emitted reference | 2,016 | `c558e49a...` | `E_FAIL` (48) |
| L2 | SFI0 ISG1 OSG1 PSV0 DXIL | re-emitted reference | 2,204 | `dcf36b65...` | **object created (49)** |
| L3 | + STAT | re-emitted reference | 4,060 | `05da31cf...` | not run (stopped at L2) |
| L4 | + STAT HASH | re-emitted reference | 4,092 | `16117038...` | not run |

Controls with DXC's original bitcode, same builder:

| control | parts | size | digest | call #48 |
|---|---|---|---|---|
| C1 | SFI0 ISG1 OSG1 DXIL | 1,864 | `d2e66361...` | `E_FAIL` (48) |
| C2 | + PSV0 | 2,052 | `3cf58b09...` | object created (49) |
| C3 | + PSV0 STAT | 3,908 | `60ccc161...` | object created (49) |
| C4 | + PSV0 STAT HASH | 3,940 | `ffafbeeb...` | object created (49), byte-identical to the accepted container |

So at call #48 **PSV0 is required**; STAT and HASH are optional. The ladder
stops at rung 2 with the re-emitted reference accepted. The earlier record
"PSV0/HASH/STAT are not required; minimal parts work" is superseded: the
`E_FAIL` seen for minimal parts (C2c, category A/B) was the missing PSV0, not
the module.

### The 49th PSO is created with the title's lowered module

The console container's own `SFI0`/`ISG1`/`OSG1`/`PSV0` were combined with the
lowered 49th module (`shader-49-flags-a.bin`, 28,024 B, flags `0x100010`,
triple `dxil-ms-dx`) in a DXC-shaped `DXIL` part and a fresh digest:

```text
pso49-console-parts-flags-a.dxbc  28,340 B
parts SFI0 ISG1 OSG1 PSV0 DXIL
digest 421b97ed6b21f259a1ca96ca55b91c28
sha256 14823b6ba7e4e8c3abc6367f758a64a77fd27aa6d81025ddfce19a88a86735ff
DXIL part: program 0x50065, size 0x1B64 (7,012 words = 24 + 28,024), "DXIL",
           DXIL version 0x105, offset 0x10, bitcode 0x6D78
SFI0/PSV0: the title's parts (PSV0 = raw UAVs 11/0, CBV 76, SRV 0/48)
```

Submitted at call #48 through `RIPTIDE_SHADER_PROBE` (the production loader
still forwards the console container):

```text
D3D12-PSO compute call #48 ... blake3=5e68767498c57eb6 bytes=38248
SHADER-PROBE lowered=28340 original=38248 path="...pso49-console-parts-flags-a.dxbc"
D3D12-PSO compute object=0x1e5f963d3d0 root=0x1e529006820 cs=0x7ff93d31c1b0 ... -> created
```

Run totals: **49 host PSOs created, 0 failed, 0 draws**. The 49th is the
title's own lowered module, not a DXC reference; only its container was
supplied by the probe. The production path (no probe) still needs the loader to
build this container.

### The next shader (call #49, the 50th PSO)

The title continues to the next compute PSO:

```text
D3D12-PSO compute call #49 cs=... from=riptide-image-...+0x29370 bytes=11840
  magic=[44,58,42,43] blake3=caa78b8ca62bc3d6
SHADER-CONSOLE-ONLY intrinsic="xbox.V_PK_MAX_F16Marxbox.V_PK_MIN_F16" lowering=None
  ... blake3=caa78b8ca62bc3d6 -> E_NOTIMPL
```

So the 49th slice is closed by the probe; the next stopping point is the 50th
shader's console intrinsics `xbox.V_PK_MAX_F16` / `xbox.V_PK_MIN_F16` (the
pre-pass reports the concatenated name). The title then crashes (breakpad); the
launcher refuses the upload and removes the dump, as designed.

### Verdict

- The writer's encoding is host-consumable: the re-emitted DXC reference
  (1,888 B) and the title's lowered 49th module (28,024 B) are both accepted.
- The container is the contract: a DXC-shaped `DXIL` part (24-byte header +
  bitcode), the title's `SFI0`/`PSV0`, and DXC's retail digest over
  `container[20..]`. The raw UAV formats and CBV 76 are accepted with the
  title's PSV0.
- The next work is (1) the loader-side container rebuild for the lowered 49th
  module, then (2) the 50th shader's `xbox.V_PK_MAX_F16`/`xbox.V_PK_MIN_F16`
  intrinsics. The recompile is not required by this evidence.

Counts for this run: 49 real host PSOs (the 49th delivered by the probe
container), 0 draws. The earlier bind-0 DXC reference remains a path probe.


## The default loader path creates the 49th PSO (no probe)

### Contract

The loader parses the console container with the named `parse_console`
(`crates/riptide-dxbc/src/lib.rs`), replaces only the `DXIL` part with the
DXC-shaped 24-byte header + bitcode, lets `replace_part` write DXC's retail
digest, runs `riptide-verify` on the result, and submits the **full 9-part
container**:

```text
SFI0 ISG1 OSG1 PSV0 RTS0 STAT ILDN HASH DXIL
```

No probe-specific part and no probe environment variable. `Container::parse`
stays strict; `parse_console` is the only relaxation, pinned by the synthetic
112-byte XDAT fixture in `crates/riptide-dxbc/tests/container.rs`:

- strict `parse` rejects the console program record (`XdatEntryOverlap`),
- `parse_console` accepts it (bitcode range and `xbop`),
- `replace_part` keeps the other parts byte-identical and refreshes the digest.

The loader lowering uses the title's original entry flags (`0x900010`); no
constant is mutated. Only the two `xbox.TypedLoad.i32` calls are lowered.

### Default run (no `RIPTIDE_SHADER_PROBE*`)

```text
D3D12-PSO compute call #48 ... blake3=5e68767498c57eb6 bytes=38248
SHADER-VERIFY ok: checksum: ok (DXC retail 97db918584268161945bb57af349827d)
SHADER-REBUILD original=38248 rebuilt=31956 blake3=5e68767498c57eb6
D3D12-PSO compute object=0x1d479586400 ... -> created
objects=49 failed=0 rebuilds=1 verify_ok=1 prepare_fail=0 console_only=1
```

The rebuilt container is 31,956 B with digest `97db9185...`: the full 9-part
console container from `shader-49.bin` with the DXIL part replaced by the
lowered module. `riptide-verify` reports the retail checksum, all 9 parts
(including RTS0/STAT/ILDN/HASH) and the module `dxil-ms-dx` cs 6.5. The host
creates the PSO.

### The 50th shader

The same run reaches call #49 (the 50th PSO, 11,840 B, blake3
`caa78b8ca62bc3d6`) and stops by name:

```text
SHADER-CONSOLE-ONLY intrinsic="xbox.V_PK_MAX_F16Marxbox.V_PK_MIN_F16" lowering=None -> E_NOTIMPL
```

`prepare` did not rebuild it: no lowering is known for those two intrinsics.

Counts: **49 real host PSOs, 0 draws, 49 default**. The 49th is no longer
probe-delivered; the bind-0 DXC reference remains a path probe only.


## The 50th shader: DXC half2 min/max reference accepted at call #49

The 50th module (call #49, 11,840 B, blake3 `caa78b8ca62bc3d6`) is `dxil-ms-xb2`,
DXIL 1.5, cs 6.5, **numthreads 64**, entry flags `0x880030`. Its resources are
**no SRV**, raw UAVs 0/1 (format 11), CBV 0 (format 16). It calls
`xbox.V_PK_MIN_F16` and `xbox.V_PK_MAX_F16`.

### Reference (DXC 1.8.2502.11)

`bit_cast` is not available in this `dxc`; `asfloat16`/`asuint16` carry the
16-bit reinterpret. The reference does packed half2 min and max on an i32 split
into two 16-bit lanes:

```hlsl
RWByteAddressBuffer U0 : register(u0);
RWByteAddressBuffer U1 : register(u1);
cbuffer CB0 : register(b0) { uint4 Count; };

[numthreads(64,1,1)]
void main(uint3 id : SV_DispatchThreadID) {
    uint addr = id.x * 4;
    int a = (int)U0.Load(addr) + (int)Count.x;
    int b = (int)U1.Load(addr);
    uint16_t2 ah = uint16_t2((uint16_t)a, (uint16_t)(a >> 16));
    uint16_t2 bh = uint16_t2((uint16_t)b, (uint16_t)(b >> 16));
    half2 ha = asfloat16(ah);
    half2 hb = asfloat16(bh);
    half2 lo = min(ha, hb);
    half2 hi = max(ha, hb);
    uint16_t2 l = asuint16(lo);
    uint16_t2 h = asuint16(hi);
    U0.Store(addr, ((uint)l.x | ((uint)l.y << 16)) ^ ((uint)h.x | ((uint)h.y << 16)));
}
```

```text
dxc -T cs_6_5 -E main -enable-16bit-types -HV 2021 -Fo half2-ref.dxbc half2-ref.hlsl
```

The reference is `dxil-ms-dx`, DXIL 1.5, cs 6.5, 64 threads, UAVs 0/1 raw,
CBV 0 16 B, and **0 xbox declarations**; it declares `dx.op.binary.f16`.

Reference container (the 50th's SFI0/ISG1/OSG1/PSV0 + the reference DXIL,
DXC-shaped, fresh retail digest):

```text
ref50-min-psv0.dxbc  1,904 B
parts SFI0 ISG1 OSG1 PSV0(152 B) DXIL
digest bbbb0a117b5fb47817f3fbf0bef5e755
riptide-verify: ok, 5 parts, dxil-ms-dx, cs 6.5
```

### Probe at call #49

The 49th is rebuilt natively; the reference is the hash-scoped debug probe
(`RIPTIDE_SHADER_PROBE_HASH=caa78b8ca62bc3d6`):

```text
SHADER-PROBE lowered=1904 original=11840
D3D12-PSO compute object=0x279f95c5a70 ... -> created
objects=50 failed=0 rebuilds=1 console_only=1
```

So the host accepts the packed half2 min/max mapping with the 50th's
PSV0/root signature. The next shader (blake3 `28918b7150a7aad5`, 11,052 B) uses
the same two intrinsics and still stops at `E_NOTIMPL`; the same lowering
covers it.

Counts: **49 default; 50 with the call-#49 probe.** The 50th is not a default
PSO until `xbox.V_PK_MIN_F16`/`xbox.V_PK_MAX_F16` are lowered and the default
path reaches it.


## The 50th and 51st are default: 53 host PSOs

### The packed half min/max lowering

The 50th's intrinsic signature is `{half,half} (i32, {half,half}, {half,half})`,
not a packed i32. The accepted DXC reference proves the host mapping:
`dx.op.binary.f16` with `FMin = 36` and `FMax = 35`, per half lane.

The converter now:

- writer: `TypeDef::Half` (LLVM type record 10), `half()`, `half_const()`;
- reader: `Module.globals` from `MODULE_GLOBAL` (pointee type and address space);
- lowerer: maps globals and `Half`, lowers `xbox.V_PK_MIN_F16`/`MAX` to two
  `dx.op.binary.f16` calls (36/35) with `extractvalue`/`insertvalue`, and drops
  both console declarations;
- loader: both names are in `UNSUPPORTED_XBOX_INTRINSICS` with a lowering.

The lowered 50th is 7,520 B, `dxc -dumpbin` clean, no `xbox.*` declarations,
`dx.op.binary.f16` retained. Tests cover the packed-half lowering, the
pre-pass names and the writer's half type.

### Default run (no `RIPTIDE_SHADER_PROBE*`)

```text
call #48  38248 -> rebuilt 31956  digest 97db9185...  object
call #49  11840 -> rebuilt 10572  digest f4e45424...  object
call #50  11052 -> rebuilt 10100  digest 2c60c318...  object
call #51   4404 -> object (no rebuild)
call #52   5284 -> object (no rebuild)
objects=53 failed=0 rebuilds=3 verify_ok=3 prepare_fail=0 console_only=0
draws=0 dispatches=0 copies=0
```

The 50th and 51st rebuilt containers are the full console containers (9 parts)
with the lowered DXIL part and fresh retail digests; the host creates them. The
52nd and 53rd containers pass the pre-pass unchanged. The title then crashes;
the breakpad upload is refused and the dump removed, as designed.

Counts: **53 default host PSOs, 0 draws**. The 50th/51st are no longer
probe-only; the DXC reference remains a path probe, not the delivery.


## Crash naming (the 53-PSO default run)

The run after the 53rd PSO ends in the title's assert, not an access violation and
not a submit call.

1. **Exception**: `EXCEPTION_BREAKPOINT` (`0x80000003`) at the title's `int3`
   (`BREAKPOINT rip=0x7ff8cba0c2c5 game_scarlett_master.exe+0x1e6c2c5`). The only
   `EXCEPTION-OTHER` lines are `0x40010006` (DBG_PRINTEXCEPTION_C, Breakpad's
   debug-string prints), not the crash. No `0xC0000005`, no `0xE06D7363`, no
   `0xC0000409`, no stack overflow.
2. **Fault**: `0x7ff8cba0c2c5` = `game_scarlett_master.exe+0x1e6c2c5`, the title's
   `int3` (BREAKPOINT frame 4). Frames 0-3 are the loader's breakpoint/VEH handler;
   frames 5-10 are title; frame 11 is system. The VEH stack is the captured stack; no
   minidump analysis was needed.
3. **Last HLE slot**: **device vtable `+0x250` (slot 74)** at `0x1e6c2bb`, result
   `E_NOTIMPL` (`0x80004001`). The title asserts on the negative HRESULT:

   ```text
   0x1e6c2a0 mov rcx,[rip+0x68eda59]   ; device
   0x1e6c2a7 mov rdx,[rip+0x53537fa]   ; arg1
   0x1e6c2ae lea r9,[rip+0x5353a13]    ; arg3
   0x1e6c2b5 mov r8d,esi               ; arg2 (0x185c0 at the breakpoint)
   0x1e6c2b8 mov rax,[rcx]
   0x1e6c2bb call [rax+0x250]          ; device slot 74
   0x1e6c2c1 test eax,eax
   0x1e6c2c3 jns 0x1e6c2c6
   0x1e6c2c5 int3                       ; title assert
   ```

   The slot is served by `device_missing_unknown`; the SDK header puts the
   `ID3D12Device8` resource group at this offset (the header repeats the
   `GetResourceAllocationInfo` declarations, so `0x250` is the hard identity).
   The last **recorded** HLE slot is device vtable `+0x1E8` (slot 61) at
   `+0x12b981e`, also `E_NOTIMPL` (`Device.Unknown`, recorded once); the title
   ignored it. The first-only dedup suppressed the slot-74 record. The BEHAVIOR
   ring shows `call #15` / `last4 #3` as that slot; `call #14` is the last success.
4. **Last successful D3D12**: `BEHAVIOR call #14 Device.CreateRootSignature` `S_OK`
   (the `D3D12-ROOT-SIG object=0x25ef984f860 ... bytes=92`); the last command list
   close was `S_OK` (585 lists). Ignored HRESULTs: `Device.CreateQueryHeap`
   `E_NOTIMPL` (call #7) and the slot-`0x1E8` `Device.Unknown` `E_NOTIMPL` (call
   #15). The slot-`0x250` `E_NOTIMPL` was not ignored: it is the assert.
5. **#56 check: not confirmed.** The crash slot is a device method, not
   `Queue.ExecuteCommandLists` (queue slot 10); the title never called the submit
   slot. Do not wire #56 on this evidence; the gate is the device vtable slot(s).
6. **Dump policy**: the loader's VEH captured the stack; no minidump analysis. The
   title's Breakpad wrote the dump, the upload was refused (`NET-REFUSE`), and the
   cache's `temp` directory is empty (no retained dump).

## Rebuild scope

The production rebuild is content-scoped: `prepare` runs the whole-container
pre-pass and rebuilds only when the DXIL bitcode contains a lowerable console
intrinsic. In this run 3 of the 5 new PSOs rebuilt (49th typed load, 50th and 51st
packed half) and 2 passed untouched (52nd and 53rd); the 48 earlier PSOs never
parsed. The debug `RIPTIDE_SHADER_PROBE` override is the only hash-scoped gate
(`RIPTIDE_SHADER_PROBE_HASH`). This is not "rebuild every console shader".


## `RegisterPagePool` (device slot 74 / `0x250`)

### Translator reference

`public-v082` @ `70fb13b` (`GPL-3.0-or-later`), `crates/victory-gpu/src/resource.rs`;
the table is `device.rs:540-541` (`f[74] = resource::register_page_pool`,
`f[75] = resource::unregister_page_pool`):

```rust
/// Device method 0x250: `(address, page count, handle out)`.
pub(crate) extern "system" fn register_page_pool(
    _: This,
    address: u64,
    pages: u32,
    out: *mut usize,
) -> HRESULT {
    if out.is_null() || pages == 0 || !address.is_multiple_of(KIB_64) {
        return E_INVALIDARG;
    }
    tracing::debug!(address = format_args!("{address:#x}"), pages, "page pool");
    let mut pools = page_pools();
    pools.push(Some((address, pages)));
    // SAFETY: checked non-null; the title passes room for a handle.
    unsafe { out.write(pools.len()) };
    S_OK
}
```

The translator's `create_at_address` (slot `0x428`) takes any non-zero address and
**never consults `PAGE_POOLS`**; the pool is a handle/bookkeeping record, not a
placement contract. The contributor's contract note is #295 (open); this implementation
does not block on it.

### Our contract

Call: `(this, address, pages, out)`; the disassembly at `+0x1e6c2bb` puts the base in
`rdx`, `0x185c0` pages in `r8d`, and the handle pointer in `r9`.

**Followed:** the signature, the non-null `out`, `pages != 0`, the 64 KiB alignment, the
1-based handle, the `Vec<Option<...>>` table and the `unregister` pairing.

**Different:**
- The whole range must lie in a modeled GPU VA (`xmem::modeled_range`: 32, 40 or
  41..47 bits); an out-of-model pool returns `E_INVALIDARG`, not a blanket `S_OK`.
- The record is `PagePool { base, pages, bytes, alignment, bits }`; the call has no
  `kind`, so the recorded kind is the modeled width (40 here) and the 64 KiB page.
- The placed-resource path (`create_placed_resource_x`, slot 133) requires a 40-bit
  address to be inside a registered pool and logs the pool; the early 32-bit
  write-heavy resource is unaffected. The translator's `create_at_address` does not do
  this, so its success is not a placement contract; ours is.
- A pool outside the model fails at registration, not at the title's later assert.

### Implementation

`hle/page_pool.rs` (table, `register`/`unregister`/`get`/`containing`, tests),
`xmem::modeled_range`, the device table slots 74/75, and the 40-bit placed-resource
check. The pool tests are 3; the loader suite is 168.

### Run

```text
D3D12-PAGE-POOL register handle=1 base=0xe1c800000 pages=99776
  bytes=6538919936 end=0xfa2400000 alignment=0x10000 bits=40
```

The pool is 6.09 GiB at 60.4 GB, 64 KiB aligned, wholly inside the 40-bit model. The
title passes it. Then:

```text
BEHAVIOR call #14 Device.CreateConstantBufferView hr=0x0
BEHAVIOR call #15 Device.CreateRootSignature hr=0xffffffff887a0005
BREAKPOINT rip=0x7ff8cc014606 game_scarlett_master.exe+0x2474606
```

The next assert is **not** the ignored slot 61. It is the title's error helper `int3` at
`+0x2474606` after `Device.CreateRootSignature` (slot 16) returned `0x887A0005`
(`DXGI_ERROR_DEVICE_REMOVED`). The last success is
`Device.CreateConstantBufferView` (`call #14`). The ignored `Device.Unknown` slot 61
(`call #13`) and `Device.CreateQueryHeap` (`call #5`, `E_NOTIMPL`) are before it and
not the gate. The root-signature host call needs the device-removed reason next.

Counts in this run: 53 PSOs, 585 lists, 0 draws, 0 dispatches, 0 copies. The title's
Breakpad wrote `T:\8f23350d-...dmp`, the upload was refused (`NET-REFUSE`), and the
cache `temp` is empty: no dump retained, no upload.


## The device was already removed at the CBV: `DXGI_ERROR_INVALID_CALL`

### Raw host HRESULT (not synthesised)

`D3D12-ROOT-SIG host_hr=0x887a0005 node_mask=1 bytes=116` is logged before the
wrapper returns. The earlier root signatures log `host_hr=0x00000000`; the wrapper
returns the host HR unchanged.

### First observation

With `RIPTIDE_DEVICE_REMOVED_PROBE=1`, the host's `GetDeviceRemovedReason` is
queried after the host creations/submits (PSO, resources/heaps, CBV, queue
execute/signal/present, root signature):

```text
DEVICE-REMOVED first=true  label=Device.CreateConstantBufferView reason=0x887a0001 (DXGI_ERROR_INVALID_CALL)
D3D12-ROOT-SIG host_hr=0x887a0005 node_mask=1 bytes=116
DEVICE-REMOVED first=false label=Device.CreateRootSignature     reason=0x887a0001 (DXGI_ERROR_INVALID_CALL)
```

So the device was already removed at **call #14, `Device.CreateConstantBufferView`**
(the host method is void; the BEHAVIOR HR is `0x0`), and `CreateRootSignature` at
call #15 only observes it. It is **not** `DEVICE_HUNG` (`0x887A0006`), `DEVICE_RESET`
(`0x887A0007`) or `DRIVER_INTERNAL_ERROR` (`0x887A0020`); it is
**`DXGI_ERROR_INVALID_CALL`**, the reason the runtime records when an API call was
invalid.

### The pool is not the cause

`D3D12-PAGE-POOL register handle=1 base=0xe1c800000 pages=99776 bytes=6538919936
end=0xfa2400000 alignment=0x10000 bits=40` is a CPU-only record. There is no
`D3D12-PAGE-POOL resource` line and no 40-bit placed resource before the CBV, so the
6.09 GiB pool did not create a host heap or placed resource. The first observation is
the CBV.

### Suspect

The CBV's host descriptor/handle or its GPU address: the title's console VA differs
from the host resource's GPU VA, and the host records `DXGI_ERROR_INVALID_CALL` on the
view write. The next slice is the CBV translation (`create_constant_buffer_view`,
`host_handle`/`BufferLocation`), not root-signature flags.

Counts: 53 PSOs, 0 draws; cache `temp` empty (no retained dump), upload refused
(`NET-REFUSE`).


## Probe verification: the reason slot is not trustworthy yet

The `0x887A0001` from `GetDeviceRemovedReason` is not accepted as a reason; the probe
was verified before use.

### Device vtable at runtime

The host device is `0x1ee5c2b1d10` (the pointer `D3D12CreateDevice` returned). Its
vtable `0x7ff8eff49078` was enumerated, entries 32..38:

```text
slot32=0x7ff8efd48000  slot33=0x7ff8efde1300  slot34=0x7ff8efd75450
slot35=0x7ff8efd78b70  slot36=0x7ff8efd7f1c0  slot37=0x7ff8efd528e0
slot38=0x7ff8efd5c3e0
```

The order is the SDK order (33 `OpenSharedHandleByName`, 34 `MakeResident`, 35
`Evict`, 36 `CreateFence`, 37 `GetDeviceRemovedReason`, 38
`GetCopyableFootprints`). The 37 call is therefore the reason method by position, but
its `0x887A0001` still does not prove the device reason: the `this`/call needs the
fence oracle.

### The fence oracle itself is not usable yet

`RIPTIDE_FENCE_ORACLE=1` creates one host fence (`CreateFence` 36), signals it once
on the first host queue, and queries `ID3D12Fence::GetCompletedValue` (PC 7):

```text
FENCE-ORACLE init host=0x1ee5c2b1d10 queue=0x1ee51f8ecd0 fence=0x1ee335580c0
  signal_hr=0xeff4bab8 requested=1
```

`0xeff4bab8` is not an HRESULT, and the fence `GetCompletedValue` call did not reach
the `Device/Queue` stage; the loader ended with **0 PSOs**. The queue/fence slots are
shifted like the `pc` table (`pc::queue::SIGNAL` is 14 while the PC header's queue
`Signal` is 13; `pc::queue::EXECUTE_COMMAND_LISTS` is 10 while the PC value is 9).
The oracle must use the runtime-enumerated queue/fence slots, not the current `pc`
constants. The reason call's `this` cannot be validated until then.

The raw `CreateRootSignature host_hr=0x887a0005` remains a real host return. **No
first stage and no reason are recorded from this run**; the `0x887A0001` stays
unproven. The previous 53 PSOs / 0 draws run stands; this diagnostic run reached 0.

No dump retained (cache `temp` empty), no upload.
