# Typed load lowered and re-emitted (2026-12-02, #77)

The converter now rewrites the two `xbox.TypedLoad.i32` calls while mapping the
console module to the writer, and drops the console declaration.

## Lowering

The call is `(i32 138, %handle, i32 %index, i32 65)`, where `65` is the GFX10
buffer format `16_16_16_16_UNORM` (`buffer_format(65)`), and the shader reads the
channels as raw integers (`%x & 15`, `%x << 4 & 3840`). The result type is
`%dx.types.ResRet.i32`.

For each call the converter emits:

1. `dx.op.bufferLoad.f32` (`i32 68, handle, index, i32 0`) with the resource
   type's conversion applied by the typed load;
2. for each of the four channels: `extractvalue`, `fmul 65535.0`, `fptoui`
   (the translator's `bufferLoad.f32` + `*max`/`fptoui` rewrite, which recovers
   the 16-bit field);
3. `extractvalue` of the status (component 4);
4. an `undef` `%dx.types.ResRet.i32`, filled with `insertvalue` at `[0..3]` and
   the status at `[4]`.

The aggregate replaces the original call's value, so every use keeps its type.
The `xbox.TypedLoad.i32` declaration is not emitted: the lowered module must not
contain the console-only name (the pre-pass scans names).

## Real blob

```text
cargo run -p riptide-dxil --example lower -- shader-49-bitcode.bin lowered.bin
magic=42 43 C0 DE 21 0C
bytes=28108 (input 24804)
triple="dxil-ms-xb2" values=21 constants=96 metadata=48 named=7
"main": blocks=275 insts=3254 calls=556 typed_loads=0
```

3,254 = 3,218 + 2 x 18 (call + 4 extracts + 4 multiplies + 4 truncations + 5
inserts) - 2 original calls replaced. Calls stay at 556 because each console
call becomes exactly one `bufferLoad.f32` call. Constants grow by three
(`68`, `0`, `65535.0`).

## Test

`lowers_the_console_typed_load_to_buffer_load_f32` builds a module with the
console declaration and one call through the writer, reads it, lowers it, and
reads the result: no `xbox.TypedLoad.i32` function remains, one
`dx.op.bufferLoad.f32` exists, and the body has one call, four `fptoui` casts
and five `insertvalue`s. 25 reader tests, clippy clean.

## Host probe

Not run yet: the title executable is not reachable on this machine (`D:` holds
only VeraCrypt; `T:` holds the game data but no `.exe`). The probe is
`RIPTIDE_SHADER_PROBE=<lowered.bin>` plus `tools/run-bounded.ps1 -RealDevice`;
the pre-pass must pass (no console name) and the host should report the 49th
PSO. The pre-pass deny stays until that run succeeds.
