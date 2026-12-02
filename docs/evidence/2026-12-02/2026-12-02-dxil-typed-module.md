# Console DXIL 3.7 typed module (2026-12-02, #77)

The reader now produces the typed module the converter needs: types, module
values, constants, and a decoded function body with resolved value IDs.

## Value IDs

DXIL 3.7 encodes an instruction operand as a **relative** ID, `InstID - ValID`
(`BitcodeWriter.cpp::PushValueAndType`/`pushValue`). When the subtraction
underflows, the operand is a forward reference and the next operand is its type
(`BitcodeReader.cpp::getValueTypePair`). Phis use signed VBRs
(`pushValueSigned`/`getValueSigned`).

IDs are contiguous and consume:

1. module values in record order (globals, functions, aliases);
2. module constants (each constant record; `SETTYPE` is skipped);
3. each function's local constants (its nested `CONSTANTS_BLOCK`);
4. one ID per **non-void** instruction, in record order.

Basic blocks are not in the value space; a block ends at its terminator
(`Ret`, `Br`, `Switch`, `Unreachable`), and phis lead their block.

Constants are sign-rotated (`decodeSignRotatedValue`): even is positive, odd is
negative, 1 is the minimum.

Char6 strings are six-bit indices into
`abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789._`, not raw
bytes. The reader now maps them, so the type names are the real ones
(`dx.types.ResRet.i32`, `dx.types.Handle`, ...).

## Real module

The 24,804-byte console blob (`shader-49-bitcode.bin`, temp only):

```text
triple="dxil-ms-xb2"
values=21 constants=17
  fn0  name="main" ty=1 proto=false body: base=114 blocks=275 insts=3218
  fn1..fn20 declarations
calls in "main": 556 total
  inst56 value=168 call xbox.TypedLoad.i32
  inst98 value=207 call xbox.TypedLoad.i32
```

`base = 114 = 21 functions + 17 module constants + 76 function constants`.
The two typed-load sites are instructions 56 and 98, with values 168 and 207;
each takes four operands (the intrinsic's `[i32, Handle, i32, i32]` signature).
Terminator counts: 269 `br`, 5 `switch`, 1 `ret`.

## Tests

`cargo test -p riptide-dxil` -> 18 passed:

```text
types:    parses_a_synthetic_type_block, parses_anonymous_structs_and_functions,
          rejects_the_wrong_block
constants: decodes_integers_and_the_implicit_type,
          decodes_floats_aggregates_and_strings,
          sign_rotated_round_trips_small_values, rejects_the_wrong_block
function: decodes_a_void_call_with_an_explicit_function_type,
          decodes_a_forward_reference_with_its_type,
          decodes_phi_with_a_negative_signed_value,
          rejects_an_unknown_instruction
module:   assembles_values_constants_and_a_body
bitcode:  6 reader tests
```

Clippy is clean. Nothing title-derived is in the repository; the blob stays in
`%TEMP%\opencode`.

## Next

The `!dx.*` metadata (entry point, version, resources) and then the mapping to
`riptide-dxil-writer` (`Module::write(&Target)`, `Target::new(triple,
data_layout)`, `Module::insert_value` for the `ResRet` aggregate). The writer's
current `Term` has no switch and its ops have no alloca, which the console body
needs; that extension belongs to the integration.

Pre-pass and allow list unchanged; 48 PSOs; 0 draws.


## Metadata (2026-12-02)

`METADATA_BLOCK` records decode with LLVM 3.7's codes: `1` string, `2` value
(type + value ID), `3` node (operands are 1-based, `0` is null), `4` name, `10`
named node (direct 0-based IDs), `6` kind (no ID). IDs follow record order, which
is the writer's creation order.

The real module has 48 definitions, 7 named nodes and 18 kinds:

```text
!xbox.compiler.options = [2]      !dx.resources     = [31]
!llvm.ident            = [4]      !dx.entryPoints   = [39]
!dx.version            = [7]      (i32 1, i32 5)
!dx.valver             = [9]      (i32 1, i32 8)
!dx.shaderModel        = [12]     ("cs", i32 6, i32 5)
```

`!dx.entryPoints` holds the function value `@main` (type 2 = pointer to its
`void ()` function type, value ID 0), the name, a null signature, the resources
node and the shader-attribute node. `!dx.resources` is the SRV/UAV/CBV/sampler
quad, with the console's SRV class pointer as an `undef` constant. This is
exactly the writer's `md_str`/`md_value`/`md_node`/`named_md` surface.

Tests: 21 (three metadata tests). Clippy clean.
