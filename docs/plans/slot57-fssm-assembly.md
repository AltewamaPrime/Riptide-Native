# Slot-57 six-packet records: offline FSSM assembly

Status: one record assembles and translates end to end (Run 492). Offline only:
the runtime keeps `E_NOTIMPL` for slot 57, no pack entry is built, and the
translator is not called at run time.

## Corpus (Run 492, recorded first)

25,208 unique six-packet records from a 120 s capture; **11,331 unique shaders**
(**Ps 9,991, Vs 1,340**; pair2 is pixel `exp mrt0`, pair4 is vertex
`exp pos0`/`param*` - the line below used the pre-Run-498 swapped labels; no
Ms/Cs) and **10,277 distinct `(vs,ps)` pipeline variants**. The set is flat
after 60 s (10,277 variants at 60, 90 and 118 s),
100,332,416 bytes of unique console code. Running the *previous* four-packet
FSPX assembler over every record translated 0: the slot-67 form rejects the
slot-57 metadata (`FSPX code size disagrees`). None of the 11,331 shaders
appears in the 8,600 programs of the 24,891 existing stream containers.

## The six packets

The 0x68-byte descriptor (measured in Runs 427/435/436; the reference agrees):

| offset | packet | size observed | decoded |
|---|---|---|---|
| `+0x00` | root signature pointer | — | no (pointer) |
| `+0x08` | state blob | 380..464 B | no |
| `+0x18` | input layout (D3D12 input elements) | 80..224 B | no |
| `+0x28` | program A: **pixel** code (`exp mrt*`) | 256..1,600 B | **yes** (GFX10) |
| `+0x38` | stage blob A (kind-2 graphics) | 104..1,040 B | **yes** (v2 records) |
| `+0x48` | program B: **vertex** code (`exp pos0/param*`) | 0..1,600 B | **yes** (GFX10) |
| `+0x58` | stage blob B (kind-2 graphics) | 0..1,040 B | **yes** (v2 records) |

Program A (pixel) pairs with stage blob A and program B (vertex) with stage
blob B. The slots are fixed: `0009cb617bc76511`, `001c2870287c3f13`,
`004192231dd73fd8` and `008016ddcc47b045` all put `exp mrt0` in pair2 and
`exp pos0`/`exp param*` in pair4 (Run 498). A record with no program B is a
pixel-only preload (11,833 of 25,208); 1,317 have no program A. The earlier
"VS/PS by pairing" labels were swapped; Runs 493-497 assembled pair2 as a
vertex and pair4 as a pixel, which is why their validated modules were
stage-mislabelled.

### Stage blob (version-2 graphics metadata)

| offset | field | known |
|---|---|---|
| `+0x00` | version (`2`) | yes |
| `+0x04` | size = `len - 0x0c` | yes |
| `+0x08` | varies: `0x36, 0x46, 0x66, 0x76, 0x86, ...` (low nibble 6) | **no**; ignored (Run 437 read `0x76` as a tag and refused the rest) |
| `+0x0c` | `0x40`, first user-data dword, `0x41`-record count, `0` | yes |
| `+0x10` | records, 32 B: `0x41` resource, `0x42` view, `0x43` hash | yes |

`0x41` resource: `+0x04` kind, `+0x05` root type, `+0x08` table offset
(dwords), `+0x0c` register, `+0x14` descriptor dwords, `+0x15` first user-data
dword, `+0x16` root slot.

`0x42` view: `+0x09` class, `+0x0a` resource kind, `+0x0c` register.

`0x43`: 16-byte shader hash at `+0x04`.

## The assembled container

`native::assemble_slot57(record, stage, options)` builds, offline only:

```text
DXBC
  DXIL  0x18-byte program header, XDAT (one kind-0x0d entry), XBCH
        XBCH = zlib( FSSM )
        FSSM = "FSSM" u32 0x101 u64 payload size, payload
        payload = u64 6, record offsets (LS HS ES GS VS PS at 0x08..0x30)
          record 0x54: code offset/size, flags (+0x14, bit 5 wave32),
                       root layout (+0x28) and used (+0x30) offsets,
                       counts (+0x38), VGPRs (+0x50)
          stage data (0x24 onward, PS-sized empty form with every export
                       patch absent), then the code
  HASH  the stage blob's 0x43 digest
  SP57  the stage blob verbatim (decoded by graphics_metadata_v2)
```

The root layout is filled from the stage blob's `0x41` records: one entry per
record, `root` = the record's root type, `sgprs` = the root type's width in
user SGPRs (`slot57_sgprs`), `user_data`/`slot`/`table_offset`/`base_register`
as decoded. The used table stays empty: the v2 fields after the table offset
are the register and the view dimension, not the FSSM lower bound and stride,
and writing them as used entries changed the translation (0 of 4,000 records,
Run 492). The raw metadata also rides in `SP57`, which the translator ignores.

An unknown root type (none in the corpus: only `0`, `1`, `3`, `4`) fails as
`Slot57Unknown`, naming the type, the packet at `+0x38`/`+0x58`, the in-packet
record offset and the record hash; no default is filled.

## What is known, guessed and unknown

| item | state | failure mode |
|---|---|---|
| packet map and code pairs | **known** (Runs 427/435/436) | — |
| v2 records and hash | **known** (Run 437, +0x08 relaxation Run 492) | named `Slot57Unknown` with descriptor offset, packet size and record hash |
| FSSM framing, record, stage data | **known** (`native.rs`) | the translator's own `Malformed` |
| code placement | **known** | code hash is asserted equal |
| metadata +0x08 word | **unknown meaning**; ignored | not read; a value outside the observed set changes nothing |
| wave32 per stage | **guessed** (`Slot57AssembleOptions`, default VS wave64, PS wave32) | wrong wave size changes lane masks; the translator still emits DXIL |
| VGPR count | **guessed** (default 28) | too low corrupts spills; the translator still emits DXIL |
| root layout from the `0x41` records | **known for the observed root types** (Run 494): the user-SGPR count is the root type's width — table/resource heap/sampler heap `1` (32-bit heap address), descriptor `2` (64-bit address), root constants `dwords`, immediate sampler `0` (fixed in the root signature). The 0x41 `user_data` is the first user SGPR, `slot` the root slot, `table_offset` the range offset, `register` the base register | an unknown root type (none in this corpus: only 0, 1, 3, 4) fails as `Slot57Unknown` naming the type, the packet and the in-packet offset, and the record hash |
| used table | **unknown**; left empty | the v2 fields after the table offset are the register and the view dimension, not the FSSM lower bound and stride; writing them as used entries changed the translation (0/4,000), so they stay out |
| the root descriptor the `0x41` records omit | **resolved (Run 496/497)**: it is not a root parameter. Signature `178be3dd624a4978` (160 B), flags `0x801` = IA input layout + `CBV_SRV_UAV_HEAP_DIRECTLY_INDEXED`; parameters are a descriptor table (SRV reg 2 space 1, CBV reg 0 space 1) and root constants (reg 500, count 2), so `s[0:1]` is the driver-supplied directly indexed CBV/SRV/UAV heap base. The assembler adds a `ResourceHeap` entry at user 0 (two SGPRs); the tracer now accepts a `s_bfe_u32` of the expected high half as the same address. | the remaining refusals are the missing stage tables: the vertex output parameters (`exp param*`, 157/250 Vs) and the pixel input interpolation (`9/100 Ps`), not the address |
| addresses with two computed terms | **supported (Run 500)**: `Address` carries a second register-derived term (`dynamic2`); the tracer accepts a base plus two tracked terms (`base + scaled index`), and the lowering adds both to the byte offset. The sample's 12 Vs and 61 Ps two-term refusals are gone | the next named class: the address base itself is a root-constants dword (`s_mov_b32 s10, s11; s_mov_b32 s11, 0`, then `s_load_dwordx4 ..., s[10:11], s9` with `s9 = index << 4`); the tracer only takes a base from a parameter's first dword, so these stop at `an address in an SGPR that is no root parameter` (Vs 28, Ps 80 of the sample) |
| address bases outside the FSSM resource table | **partly supported (Run 503)**: an input SGPR the resource table does not list is a root-constants dword when the code uses it as a scalar-load base (`emit::extend_root_constants`), and an `s_bfm_b64` mask of constants is folded so a bit-mask sampler word is `Source::Constant`. Full corpus: #2 2,157 -> **1,137**, #3 2,068 -> **12**; translated share unchanged (1,006/11,331) because the moved records stop at the interpolated attribute (3,808), the opaque lane mask (3,264) or the compressed export (718) | the remaining #2 1,137 (bases not in `Smem`/`Flat`, or also used as offsets), #3 12 (XOR-built buffer descriptors), and the three later classes. The accepted root-constants base is a title value not verified offline |
| lane masks read as values (opaque) | **Run 511 implemented the minimal `s_wqm_b64 exec, exec` subset** (wave32 record, a direct `s_cbranch_execz` takes the EXEC before the wqm): the class falls **1,818 -> 1,471 (-347)** but **0 shaders convert and 0 regress** - no shader branches directly on the wqm result (the scan found 0); every one is narrowed by a compare (`v_cmpx`/`v_cmp`) first and then hits a saved-mask restore or a mask-as-data wall. Saved-mask WQM, ballots and `s_pack_ll` were not touched | the narrowed forms are not covered by the emptiness identity (they stay under the documented `Atom::Quad` approximation); the next single variable is the saved-mask restore class |
| compressed pixel exports (`exp mrt<n> compr`) | **diagnosed, not implemented (Run 506)**: all 760 are one form, `exp Color(0) compr` (two f16 values per source dword, not R11G11B10) - channels 1111 702, 1100 48, 0011 10; `done` 610, not 150 | the split is local, but the pixel output signature is the missing field: every slot-57 Ps has an empty `OSG1` (`self.s.outputs == []`), so even the 468 translated non-compressed Ps exports are no-ops; the MRT row and RTV format are the PSO's, not in the six packets. `compr` gives f16 and the channel mask 2/4, but not the row/RTV format, so a decompressed store has no proven target. Stop; keep the named class |
| pixel output signature (OSG1) | **attempted, reverted (Run 507)**: an OSG1 built from the recorded RTVs (one `SV_Target` per written `exp Color<n>`, the bound format at that index via `pc_format`; 29 = `R8G8B8A8_UNORM_SRGB`) plus an `ISG1` per interpolated attr; the non-interp `0009cb617bc76511` emits a store (DXIL 1268 -> 1515) | `dxil-validate` rejects the synthesized OSG1 (`Program Output Signature does not match expected for module`); the interp Ps then stop at `s_pack_ll_b32_b16` (100 shaders). Needs the validator's exact OSG1 form and the interp code; the option default (`num_render_targets = 0`) keeps the corpus unchanged; Run 508 identified the host builder (`shader.rs:970-998` / `container.rs:68`) and confirmed the slot-57 output already goes through it, so the disagreement is the element fields, but no working host PS OSG1 exists offline to diff (all dumps empty/compute); **Run 509 fixed it**: the OSG1 name must be `SV_Target` with the index separate (not `SV_Target0`) - `0009cb617bc76511` and `01857b9a04d3c58b` validate, 253 Ps emit colour stores, 215 fall back (211 `s_pack_ll_b32_b16`), no regression |
| VS outputs, PS inputs | **guessed (synthesised, Run 499)**: vertex outputs from `exp param<n>`, pixel inputs from `v_interp attr<n>` including the fp16 `v_interp_p1ll_f16`/`v_interp_p2_f16` VALU forms (Run 504), index-linked, names `TEXCOORD<n>`; VM inputs (IA layout) still unused | the console links by index; a title keying on semantics would get the right register flow and the wrong name; the DXIL validator cannot detect it |
| state blob, input layout | **not decoded**; unused | none in this path |
| v2 `0x42` views | **decoded, carriage only** | no FSSM view table exists |

### Bounded sample (Runs 494-500)

The first 250 unique Vs and 100 unique Ps from the dump, sorted by record
name, with a program and decodable metadata:

| stage | 494 | 496 | 497 | 498 | 499 | 500 |
|---|---|---|---|---|---|---|
| Vs | 3/250* | 3/250* | 3/250* | 64/250 | 215/250 | **215/250 (86.0 %)** |
| Ps | 6/100* | 14/100* | 17/100* | 1/100 | 3/100 | **3/100 (3.0 %)** |

\* Runs 494-497 labelled pair2 as Vs and pair4 as Ps; the corrected stages are
Run 498. Before Run 499 the signatures were empty; Run 500 added the second
address term.

| refusal class (corrected stages) | Vs (250) | Ps (100) |
|---|---|---|
| vertex param export / pixel interpolation | 0 | 0 |
| `an address with two computed terms` | **0** (was 12) | **0** (was 61) |
| `an address in an SGPR that is no root parameter` (base in a constants dword) | **28** (was 16, +12) | **80** (was 19, +61) |
| `a compressed export is not supported` | 0 | 4 |
| `untracked high half` | 0 | 0 |

All 73 two-term refusals moved to the constants-dword base class; none of
them translates yet, so no two-term shader is validated. The three records
that translated before Run 500 (`0009cb617bc76511`, `0140fcfe769a8159`,
`014fe1a50868cf4a`) still translate and validate.

### Full corpus (Runs 502-511)

The bounded sample above was superseded by the whole corpus: 25,208 records,
11,331 unique shaders (Ps 9,991, Vs 1,340), 10,277 `(vs,ps)` keys (10,276 with
a program), release build, 60 s.

| stage | Run 502 | Run 503 |
|---|---|---|
| Ps | 468/9,991 (4.68 %) | 468/9,991 (4.68 %) |
| Vs | 538/1,340 (40.15 %) | 538/1,340 (40.15 %) |
| all | 1,006/11,331 (8.88 %) | 1,006/11,331 (8.88 %) |
| pipelines | 261/10,276 (2.54 %) | 261/10,276 (2.54 %) |

Run 503 moved the base classes without translating a shader: #2 2,157 ->
**1,137**, #3 2,068 -> **12**. The moved records now stop at
`an interpolated attribute the stage data does not list` (3,808),
`an opaque lane mask` (3,264), `a compressed export` (718) and
`a typed root view` (383). No #2/#3 shader translates fully this build, so
none of them can be validated; the 1,006 already translated still validate
with DXC v1.10.2611 (no regression).

Run 504 diagnosed the interpolated-attribute class from the whole corpus:
all 3,808 refusals are the fp16 `v_interp_p1ll_f16` VALU form (attrs 1..9,
attr 3 the most at 1,038; `chan`/`high` vary; the packets carry no mode
field), which the synthesis did not collect. Collected, the class is 0; the
rates are unchanged and the records stop at `an opaque lane mask`
(3,264 -> 5,821), `a lane mask read as data` (368 -> 929),
`an input the signature lacks` (75 -> 386), `a compressed export`
(718 -> 760) and `a descriptor outside the heaps` (37 -> 163). No interp
record translates fully because those later classes are out of scope this
build.

Run 505 diagnosed the opaque class across the corpus: 5,821 shaders (5,696
with a parsed last def), defs `s_wqm_b64` 3,755, `s_mov_b64` 1,146,
`s_and_b64` 330, `s_andn2` 244, `s_and_saveexec` 194, loaded 22; used 83 %
as branch/exec conditions (`s_cbranch_execz` 3,954, `s_cbranch_vccz` 741,
`s_endpgm` 867) and ~1 % as data. They are execution masks, not lane-id
values, and 64-lane masks are host-width dependent (the `console_lanes` path
models them only when the host wave equals the console wave). Faking a
32-lane host reading of them is unsound, so nothing was implemented and the
rates/classes are unchanged from Run 504.

Run 507 tried the pixel output signature from the recorded RTVs (UI PSO:
`rtv=29 dsv=20 targets=6`; one `SV_Target` per written `exp Color`, the
format via `pc_format`, plus an `ISG1` per interpolated attr). The non-interp
`0009cb617bc76511` emits a store (DXIL 1268 -> 1515), but `dxil-validate`
rejects the synthesized OSG1 (`Program Output Signature does not match
expected for module`), and the interp Ps then stop at `s_pack_ll_b32_b16`
(100 shaders). The unvalidated code was reverted; the option default keeps
the corpus unchanged and no Ps emit a validated colour store this build.

Run 508 traced the host container builder: `Shader::container`
(`shader.rs:970-998`) writes `SFI0`, `ISG1 = container::signature(inputs)`,
`OSG1 = container::signature(outputs)`, `PSV0`, `HASH`, `DXIL`; the row
fields (`container.rs:67-108`) are stream, name offset, index, system value,
component type, register, mask and rw. The slot-57 output `HostShader::dxil`
already goes through that same function, so the container and the module
share the elements; the validator still rejects `0009cb617bc76511`, which
means the disagreement is a field the hand-built input OSG1 primed, not the
writer. No working host PS OSG1 exists in the offline dumps (all empty or
compute) to diff, so the exact field is unnamed. The interp Ps still need
`s_pack_ll_b32_b16` (untouched). The corpus is unchanged.

Run 509 found the field by differential validation: 192 OSG1 row variants
(mask, rw, component type, system value, index) all failed; the name was the
discriminator - `SV_Target` with the separate index, not `SV_Target0`.
`0009cb617bc76511` and `01857b9a04d3c58b` validate (exit 0). With a
no-signature fallback, 253 of the 468 translated Ps now emit colour stores,
215 fall back (211 at `s_pack_ll_b32_b16`), and the corpus stays 1,006/11,331
= 8.88 % (no regression). The accepted row is `00 00 00 00 28 00 00 00 00 00
00 00 40 00 00 00 03 00 00 00 00 00 00 00 0f 0e 00 00 00 00 00 00` plus
`SV_Target\0`; the writer was right, the caller passed the index in the name.

Run 510 joined the 253 colour Ps to their pipelines: of the 10,276 keys, 3,124
have both stages and 7,152 are pixel-only; only **5** of the 3,124 have both
stages translating and **4** have the Ps writing colour. The 261
fully-translated pipelines are 256 pixel-only + 5 both-stage, so only 4 are
complete colour pairs. The 212 fallback Ps are 211 `s_pack_ll_b32_b16` and 1
select on an untracked mask. An AOT pack over the complete pairs would be 4
entries; the root signature is available per record, but the per-record RTV
formats are not captured (the one recorded UI state is `rtv=29 dsv=20
targets=6`). The pack is not the shortest path to a bindable scene pipeline.

Run 511 implemented the minimal `s_wqm_b64 exec, exec` subset (a wave32 record;
a direct `s_cbranch_execz` takes the EXEC before the wqm). Corpus: **1,003/11,331
both before and after, 0 gained / 0 lost**; the opaque class falls
1,818 -> 1,471 (-347), and the 347 records land on the next wall (lane mask read
as data +158, 16-bit input read +113, descriptor outside the heaps +60,
`s_pack_hh` +6, compressed export +4, `s_pack_ll` +2, select +4). No shader
branches directly on the wqm result (0 found); every one is narrowed by a
compare first and then hits a saved-mask restore or a mask-as-data use. The
handled shape is sound per half (whole-quad emptiness is the mask's emptiness;
no cross-half OR since an empty half is a no-op); the narrowed forms are not
covered by that identity and stay under the documented `Atom::Quad`
approximation. Saved-mask WQM, ballots and `s_pack_ll` were not touched.

### Synthesised stage signatures — **GUESSED** (Run 499)

The six packets name the export indices but no semantics: the vertex writes
`exp param<n>` and the pixel interpolates `v_interp ... attr<n>`. The
assembler now *synthesises* the FSSM stage tables from those indices:

- vertex outputs: one per exported parameter, row = n, param = n, usage
  generic (`TEXCOORD<n>` in the host signature; `exp pos0` is `SV_Position`
  and needs no table);
- pixel inputs: one per interpolated attribute, row = n, attr = n, mask
  0xF, so the index correspondence with the vertex output holds; the pixel's
  `SPI_PS_INPUT_ADDR` is the barycentric prefix covering the VGPRs the
  interpolations read;
- pixel outputs: `exp mrt<n>` stays `SV_Target<n>`, decoded from the
  instruction, no table.

**This is a guess, not a decode.** The console links the stages by index, so
the indices are real; the *semantics* (`TEXCOORD<n>`) are invented. A title
that keys on a semantic (a shader compiled against a specific
`TEXCOORD`/`COLOR`/`SV_` name rather than the index) would get a module with
the right register flow and the wrong name. The DXIL validator cannot detect
that: it accepts any consistent name. A runtime draw with the pair, compared
against the same draw with the container's real signature, is the check.

The link rule is enforced: a pixel input with no vertex output at that index
fails as `Slot57Unknown` (`pixel input attribute with no vertex output at
that index`, the attribute index, the record hash). The error has not occurred
in the sample.

## Two records, end to end

With the corrected stages and synthetic signatures (Runs 498/499):

| stage | record | code hash | translator | validator |
|---|---|---|---|---|
| Ps | `0009cb617bc76511` | `2f316e1c2772b7d7` | `Ok`, stage `Ps`, DXIL 1,268 B | DXC v1.10.2611: **succeeded** |
| Vs | `001c2870287c3f13` | `f2ee32943c516e7b` | `Ok`, stage `Vs`, `user_data` 12 dwords, DXIL 1,986 B | DXC v1.10.2611: **succeeded** |
| Vs (param export, synthesised) | `008016ddcc47b045` | `a60efb7db3b09fe4` | `Ok`, stage `Vs`, `user_data` 12 dwords, DXIL 2,058 B | DXC v1.10.2611: **succeeded** |
| Ps (interp, synthesised) | `0140fcfe769a8159` | — | `Ok`, stage `Ps`, `user_data` 16 dwords, DXIL 1,556 B | DXC v1.10.2611: **succeeded** |

The earlier "export-limited" row is withdrawn: with the synthetic vertex output
table `008016ddcc47b045` translates.

The validator is `tools/dxil-validate.ps1` (pinned DXC, `dxv.exe`); it runs
without a GPU. Tests: `native::tests::assembling_a_slot57_record_preserves_its_code_and_metadata`,
`..._vs_translates_as_a_vertex_shader`, `..._ps_translates_as_a_pixel_shader`
(`#[ignore]`, read `RIPTIDE_SLOT57_VS_RECORD` / `_PS_RECORD`), plus the hermetic
error and metadata tests.

## Next (not this change)

The corpus is finite (11,331 unique shaders), so an AOT pack is size-feasible,
but only a few percent translate with empty tables. The next slice is the VS/PS
signature reconstruction: map the input layout (pair1) and the state blob
(pair0) to the FSSM stage tables, then re-measure the rate. Do not batch the
remaining shaders until the signature mapping is known.
