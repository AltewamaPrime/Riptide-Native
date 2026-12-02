# Console module: reader -> writer mapping (2026-12-02, #77)

The typed module now maps onto `riptide-dxil-writer` and writes a complete
LLVM 3.7 module. This is the structural mapping only: the two
`xbox.TypedLoad.i32` calls are still present.

## Round trip

```text
cargo run -p riptide-dxil --example lower -- shader-49-bitcode.bin out.bin
magic=42 43 C0 DE 21 0C
bytes=27868 (input 24804)
triple="dxil-ms-xb2" values=21 constants=93 metadata=48 named=7
"main": blocks=275 insts=3218 calls=556 typed_loads=2
```

The prefix is `BC C0 DE 21 0C`: the DXIL-fixed LLVM 3.7 encoding. Output is
larger because every record is unabbreviated. Reading the output back gives the
same function, block, instruction, call, metadata and named-node counts, and
finds the same two typed-load sites.

## Mapping

- module values in record order (functions; globals/aliases are unsupported and
  absent), with the value symtab's names and the parameter attribute group ID;
- all constants in ID order: module constants, then each body's local constants
  (the writer keeps one list); integers via `int_const`, floats via `f32`,
  aggregate elements via their mapped constants;
- blocks in source order (`new_block` each), phis first with `phi`/`set_phi`
  (incoming values resolved after every instruction exists, so loop back-edges
  work), then body instructions, then the terminator;
- operands are resolved through the decoded value-ID table; the writer renumbers
  and lays blocks out in reverse postorder, so relative IDs are recomputed;
- metadata replayed in record order (`md_str`/`md_value`/`md_node`,
  `named_md`), giving the same 48 definitions and 7 named nodes.

Writer extensions needed by the console body (commit `886e336`): `switch` term
(record 12), `alloca` (19), general `gep` (43), vector and anonymous-struct
types, and the remaining `Bin`/`Cast` encodings. The reader stores alloca
alignment as log2 (the record holds log2+1 plus flags).

## Limits of this increment

- the intrinsic call is not lowered yet; `xbox.TypedLoad.i32` still reaches the
  output;
- globals, aliases, varargs, non-void returns, `extractelement`, distinct
  metadata and unreachable terminators return `Unsupported` (none occur in this
  module);
- loads/stores are emitted with alignment 4 as the writer's builder does.

Tests: 24 reader tests (including a writer->reader->lower->reader round trip) and
3 writer integration tests. Clippy clean.

Pre-pass and allow list unchanged; 48 PSOs; 0 draws.
