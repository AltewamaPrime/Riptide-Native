# Console DXIL 3.7 reader: first increment (2026-12-02, #77)

Started the converter's input half in a new `riptide-dxil` crate. It reads, it does
not serialize, and it does not touch the title or a device.

## What is in

- bit-level reader: VBR with the top-bit continuation, blocks, abbreviation
  definitions (`Literal`/`Fixed`/`VBR`/`Array`/`Char6`/`Blob`), unabbreviated and
  abbreviated records, and a block/record tree;
- module `target triple` and `data layout` from the 8-bit string records;
- `examples/read.rs` for a local blob.

Five synthetic tests:

```text
reads_vbr_values
decodes_an_abbreviated_char6_array
decodes_an_abbreviated_byte_string
parses_a_synthetic_module_target
rejects_a_bad_magic
```

## Real blob

The extracted 24,804-byte console bitcode (`shader-49-bitcode.bin`, temp only) parses:

```text
BC C0 DE
MODULE_BLOCK id=8 code=3 len=6198
VERSION code=1
```

then stops at the module's **BLOCKINFO** abbreviation table with `bad record`.

`llvm-bcanalyzer` 7.0.1 gives the block sequence:

```text
<MODULE_BLOCK NumWords=6198 BlockCodeSize=3>
  <VERSION op0=1/>
  <BLOCKINFO_BLOCK/>
  <PARAMATTR_GROUP_BLOCK_ID NumWords=11 BlockCodeSize=3>
  <PARAMATTR_BLOCK NumWords=3 BlockCodeSize=3>
  <TYPE_BLOCK_ID NumWords=144 BlockCodeSize=4>
    <NUMENTRY op0=73/>
    <VOID/>
    <FUNCTION abbrevid=5 .../>
    <POINTER abbrevid=4 .../>
    ...
```

The BLOCKINFO carries the abbreviation table for the module's blocks; the analyzer
prints it as an empty block, but its length word is 19 words. The first block-info
record does not decode as a plain `SETBID` under the current reader (the block-info
record stream has a console/dxc record the reader does not handle yet).

## Next increment

1. BLOCKINFO: `SETBID` plus the following `DEFINE_ABBREV` records, keyed by the
   target block, and abbreviation inheritance when that block is entered.
2. Then the typed module: types, constants, functions, instructions and `!dx.*`
   metadata.
3. Then the mapping to the writer's `Module` (contributor port #91).

The trace is env-gated (`RIPTIDE_DXIL_TRACE=1`). The blob and the LLVM 7.0.1 tools
stay in `%TEMP%\opencode`; nothing title-derived is in the repository. The pre-pass
and allow list are unchanged; the run is still 48 PSOs / 0 draws.
