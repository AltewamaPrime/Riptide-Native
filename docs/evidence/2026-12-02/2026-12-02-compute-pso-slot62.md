# Console compute-PSO slot 62 wired; the 49th shader is a console-DXIL wall (2026-12-02, #63)

Slot 62 (`0x1f0`, `CreateComputePipelineStateX`) is implemented in `d3d12_xs.rs`,
consumes the merged `riptide-render::pso::ComputePipelineDesc` / `PipelineDevice`
contract, and creates **real host compute PSOs**. The next wall is not the wiring: it is
the 49th shader blob, which the host's LLVM reader rejects.

## What the slot does

The console description is the PC compute prefix — root signature, CS bytecode, node
mask, cached PSO, flags — followed by the console extension list, which is ignored
(`victory-gpu/src/pipeline.rs:695-708`). The wrapper:

1. decodes the 56-byte console desc prefix;
2. builds `riptide_render::pso::ComputePipelineDesc`;
3. calls the host `ID3D12Device::CreateComputePipelineState` (PC slot 11) through a
   `PipelineDevice` adapter;
4. writes the real host `ID3D12PipelineState*` to the title's out pointer.

Instrument mode keeps the named miss.

## Run 90 / 92

Both runs create **48** host compute PSOs, for example:

```text
D3D12-PSO compute object=0x... root=0x... cs=0x... bytes=74508 ... extensions=0 extended=0x0
...
D3D12-PSO compute object=0x... root=0x... cs=0x... bytes=4500 ...
```

The 49th call (`#48`) differs between the runs:

- Run 90: the host returned `E_OUTOFMEMORY` (`0x8007000e`) from D3D12Core, which threw
  `_com_error`; the title then threw the same value as an `int`. The upload was refused
  and the dump deleted.
- Run 92: the host's LLVM reader aborted the process:

  ```text
  D3D12-PSO compute call #48 root=0x2aca63848c0 cs=0x7ff8fb90c1b0
    from=riptide-image-2d3fbea0ca5034e7.dll+0x2c1b0 bytes=38248
    magic=[44, 58, 42, 43] blake3=5e68767498c57eb6 node_mask=0 flags=0x0
  Program aborted due to an unhandled Error:
  Invalid record (Producer: 'LLVM7.0.1' Reader: 'LLVM 7.0.1')
  ```

  No dump was written (`DUMPS removed=0`), so this is a host-side LLVM fatal error, not a
  title crash handler path.

## The failing blob

`riptide-image-2d3fbea0ca5034e7.dll+0x2c1b0` is the 884,224-byte `XboxBvhBuilder.dll`
(the loader's prepared name). The blob is a complete 38,248-byte DXBC container:

- magic `DXBC`, total size 38,248, 9 chunks;
- `DXIL` part: version `0x105`, bitcode offset **`0x70`**, bitcode size **24,804**,
  bitcode magic `BC C0 DE`;
- the prefix before the bitcode starts with `XDAT`; the trailer is the console part.

The successful shaders have the **same** XDAT layout (offset `0x70`, `BC C0 DE`), so the
host accepts the container and the offset. The failing shader's **bitcode content** is
what the host LLVM rejects. The translator documents the reason:
`victory-shader/src/lib.rs:1-7` — the bitcode may use console-only intrinsics, so the
GFX10 code is translated in general; `victory-shader/src/dxil.rs:78-133` names the XDAT
prefix and the `xbop` trailer.

## Next stop

Shader translation for `XboxBvhBuilder+0x2c1b0` (blake3 `5e68767498c57eb6`): a console
DXIL/GFX10 blob whose LLVM bitcode the host reader cannot consume. Do not substitute a
shader or drop the PSO. The slot-62 wiring is done; this is the compute-shader
translation slice, and it blocks the first `ExecuteCommandLists` (and therefore #56).
