# 0029: A volatile private hop for the #526 NVIDIA load-to-LDS-atomic failure

- Status: accepted as temporary (2026-12-07; live-verified by run 142)
- Date: 2026-12-07
- Deciders: maintainer, lead engineer
- Supersedes: -
- Related: #526 (cleared in run 142), #759, #770, #854, #500 (merged as `1bcf759`)

## Context

### Trigger

The translated wave32 DXIL of the compute PSO `blake3=7f61193d2c0e5f22`
(6,276 B) with the exact p1-s0 root is rejected by NVIDIA with
`E_OUTOFMEMORY` (`0x8007000e`), while the AMD adapter creates the same bytes
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1203-1212`).
The module structure is not the cause: the emitter's module with an empty
`@main` creates on both adapters, and a dxc host with its full body creates on
both, while the emitter's full body fails
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1541-1557`).

The body bisect narrows the failure to one read-only load. Removing the 11th
`rawBufferLoad.f32` (call index 10) flips NVIDIA to OK, and the other 15
removals still fail. Its use chain is:

```text
%446 = rawBufferLoad.f32(139, %445, %444, undef, 1, 4)
%445 = annotateHandle(%442, { i32 11, i32 0 })   ; read-only ByteAddressBuffer
%444 = add %443, 4
%447 = extractvalue %446, 0
%448 = bitcast float %447 to i32
%450 = sub i32 0, %448
%453 = atomicrmw add i32 addrspace(3)* @lds[0], %450 seq_cst
%455 = icmp slt i32 %453, %448
%456 = select i1 %455, i32 %453, i32 %448
```

(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1599-1648`).
The trigger is the data dependency from the loaded value into the LDS atomic
and compare chain, not the load itself. The internal reason NVIDIA's compiler
rejects that dependency is UNVERIFIED; the adapter control below establishes
the behavior, not the compiler's internal cause.

### The load form, annotation and address are not the trigger

The body-control table keeps every variable except one:

| control | NVIDIA | AMD |
|---|---|---|
| annotated `RWByteAddressBuffer {4107,0}` | `E_OUTOFMEMORY` | OK |
| annotated `RWTypedBuffer {4106,1033}` | `E_OUTOFMEMORY` | OK |
| address `%443+0` | `E_OUTOFMEMORY` | OK |
| address `%443+8` | `E_OUTOFMEMORY` | OK |
| address `%443+1` | `E_OUTOFMEMORY` | OK |
| no use of the loaded result | OK (6,188 B) | OK |

(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1621-1635`).
Changing the load form to `rawBufferLoad.i32` and removing the `bitcast` is
exact for untyped dwords but still returns `E_OUTOFMEMORY` on NVIDIA; AMD
creates the 6,360 B body. Only removing the result's use flips NVIDIA, which
changes what the shader computes
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1659-1686`).

Container sections, named metadata, the datalayout, the triple, the CBV type,
`dx.valver`, `WaveSize`, the instruction mix and the flags were each ruled out
by a create control
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1418-1476`).
After those controls, the trigger is the dependency chain above, not the load's
form, annotation or address
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1599-1648`,
`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1659-1686`).

### The volatile private hop

`dependency_hop` is a post-pass on the final bitcode. It takes the last
`atomicrmw` in the first function body and checks whether its value operand
traces, through at most six `cast`/`bin`/`extract` steps, to
`dx.op.rawBufferLoad.f32` or `dx.op.rawBufferLoad.i32`; if it does not, the
pass returns the bitcode unchanged
(`crates/riptide-shader/src/emit/workaround.rs:19-43`,
`crates/riptide-shader/src/emit/workaround.rs:155-185`). It then:

1. allocates a one-element `i32` private slot at entry
   (`crates/riptide-shader/src/emit/workaround.rs:45`,
   `crates/riptide-shader/src/emit/workaround.rs:106-113`);
2. stores the atomic's original value through a volatile `i32` store in a
   predecessor block (the first block whose terminator branches to the atomic's
   block, or the atomic's block itself when none does)
   (`crates/riptide-shader/src/emit/workaround.rs:115-124`,
   `crates/riptide-shader/src/emit/workaround.rs:136`);
3. loads it back through a volatile `i32` load immediately before the atomic
   and rewrites the atomic's value operand to that load
   (`crates/riptide-shader/src/emit/workaround.rs:125-143`).

The original load and every other load stay as emitted
(`crates/riptide-shader/src/emit/workaround.rs:6-8`). Both the store and the
load are volatile; a non-volatile alloca did not flip the failure, while the
volatile store/reload did (commit `3499fd8`). For the #526 i32 atomic the value
is unchanged; the slot is currently i32-only (see Follow-up). The pass is
applied in `dxil_part` before the census is recorded, and it returns the
original bitcode when the pattern is absent
(`crates/riptide-shader/src/emit/shader.rs:1041-1048`). The fixture in
`crates/riptide-shader/tests/dependency_hop.rs` asserts that the volatile store
and load appear and that the LDS atomic and the raw load both remain
(`crates/riptide-shader/tests/dependency_hop.rs:41-56`). The fixture is
`#[ignore]` and requires `RIPTIDE_526_CONTAINER` plus dxc, so it is an offline
check, not a CI test
(`crates/riptide-shader/tests/dependency_hop.rs:5-6`,
`crates/riptide-shader/tests/dependency_hop.rs:12-13`).

Run 142 shipped the hopped pack (365,353,921 B, `sha256=cfed3a26...`, merge
`merged=7622 failed=18 duplicate=1`) and cleared #526: 0 compute-PSO failures,
`NATIVE-PSO registered`, 18 remaining `(Cs)` misses, 2,921 `Ms` PSOs created
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1697-1717`;
`docs/journal.md:3515-3521`).

### The AMD control

The same 6,276-byte wave32 body and the exact p1-s0 root create on an AMD
Radeon (`OK, bytes=6276`) and fail on an NVIDIA GeForce RTX 5070
(`E_OUTOFMEMORY 0x8007000e`)
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1205-1209`).
The group-bisect and load-control variants create on AMD, including the
variants that still fail on NVIDIA
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1586`,
`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1626-1632`).
`RIPTIDE_HOST_RDNA` and the other alternate emission profiles still return
`E_OUTOFMEMORY` on NVIDIA
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1220-1224`).
The shader, signature, metadata and root signature are therefore valid; the
failure is NVIDIA's compiler behavior on our emitted body, not a loader or DXIL
validity error
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1210-1212`).
The host wave caps differ by vendor: NVIDIA caps at 32 and AMD at 64
(`crates/riptide-render/src/host.rs:28-35`).

### The 16-key #854 limitation

Run 139's 19 irreducible pack misses are the 16 `#854` group=64 wave64 LDS keys
(`18d9`, `1d43`, `2889`, `3b02`, `6832`, `6871`, `6b82`, `888a`, `98fe`,
`9fe7`, `a09f`, `a40a`, `a4cb`, `aeac`, `f38f`, `ffa3`) plus three known
containers (`dbdb`, `02384`, `22338`)
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1383-1391`).
The 19 runtime misses are exactly those 19 merge failures
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1440-1444`).

The 16 are refused by the translation's support check, not at the atomic. A
group over 32 threads with LDS that cannot be split into two barrier-safe
32-lane waves keeps a 64-lane wave
(`crates/riptide-shader/src/emit/lower.rs:1951-2028`). The wave32 support check
in `emit_inner` then refuses the result when it still declares `WaveSize(64)`,
with `no wave32 lowering for this wave64 program`
(`crates/riptide-shader/src/emit/mod.rs:1195-1205`). The existing `exchange`
form is two host waves of 32 and does not cover an LDS read and write in one
lane-branch region; `pairs` requires group > 64; the lowering keeps wave 64 and
`WAVE64-WHY` names the reason as `group=64 lds=true [LDS in a group over 32, an
LDS read and write in one lane-branch region]`
(`crates/riptide-shader/src/emit/lower.rs:2056-2073`,
`crates/riptide-shader/src/emit/lower.rs:2079-2100`;
`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1446-1454`).
The exact pair form (one host thread carries console lanes n and n+32) is a
recorded WIP skeleton
(`crates/riptide-shader/src/emit/lower.rs:2076-2078`); the scoped
two-iteration loop is not exact, and issue #560's stop condition forbids a
best-effort transform that changes observable semantics
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1446-1454`;
commit `500121c`).

The hop does not clear the 16-key limit. The 16 keys are emitted and may take
the hop, because `emit_program` builds the shader through `Shader::finish` and
`dxil_part` before the support check
(`crates/riptide-shader/src/emit/mod.rs:866`,
`crates/riptide-shader/src/emit/shader.rs:920-921`,
`crates/riptide-shader/src/emit/shader.rs:1046-1047`), but the hop cannot
change the wave size, so the support check still refuses the result.

The run record calls this limitation `#854`; no `#854` branch, pull request or
issue existed in the three forks when it was measured
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1299-1303`).
This ADR keeps the record's name. What `#854` originally named is UNVERIFIED;
the run record only uses the number. The later repository issue #854 is the
dashboard limit, unrelated to this shader limit
(<https://github.com/Nixitov/Riptide-Native/issues/854>, accessed 2026-12-07).

### Fingerprint and pack consequence

The translator source hash covers every `.rs` file under
`crates/riptide-shader/src` (`crates/riptide-shader/build.rs:9-21`,
`crates/riptide-shader/build.rs:34-52`), so it covers `workaround.rs`.
`translation_fingerprint` combines that hash with the `VICTORY_*` switches, the
host facts (wave cap, RDNA flag, view heap limit, raw views, loop limit) and
the settings (`crates/riptide-shader/src/emit/mod.rs:399-428`).
`native_pack_flags` appends that fingerprint to the pack key, and both the
offline builder and the runtime derive the key the same way
(`crates/riptide-render/src/roots.rs:14-24`,
`crates/riptide-render/src/roots.rs:37-50`). The key is per host profile: a
pack built for wave 32 is not found under the wave 64 profile
(`crates/riptide-render/src/roots.rs:53-58`;
`crates/riptide-render/src/host.rs:176-203`).

Consequences:

- Any edit to the hop changes the fingerprint and every pack key. Entries in
  an older pack no longer match, and a pack with a sidecar is refused as stale
  with both fingerprints printed
  (`crates/riptide-loader/src/hle/native_pack.rs:94-123`).
- The hop therefore ships with a rebuilt pack. The run-142 pack above is the
  rebuilt one (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1697-1701`).
  The earlier i32-load experiment was reverted specifically to keep the
  installed pack valid, because the fingerprint covers `riptide-shader/src`
  (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1688-1690`).
- The same mechanism was already observed when an unrelated `dxbc.rs` change
  moved the source hash: 60,112 pack misses until the pack was rebuilt
  (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1231-1243`).
- The 16 `#854` keys remain misses in the wave32 pack after any rebuild,
  because they are translation refusals, not pack-key mismatches
  (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1383-1391`,
  `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1295-1296`).
- The hop adds one alloca, one store and one load and no `dx.op` call; the
  census row is recorded against the final hopped bytes but counts the pre-hop
  module (`crates/riptide-shader/src/emit/shader.rs:1041-1048`;
  `docs/evidence/2026-12-07/2026-12-07-census-after-hop.md:40-57`).

## Decision

Adopt the volatile private hop as a temporary, narrow workaround for the #526
NVIDIA failure. The pass runs on the emitted bitcode, fires only when the last
`atomicrmw`'s value traces to a raw buffer load (the #526 case is an LDS
atomic), preserves the loaded value for the #526 i32 atomic (the slot is
currently i32-only), leaves every load form in place, and rewrites only the
atomic's operand path. It is accepted because the only alternative that flipped
NVIDIA without changing semantics at the source level was materializing the
value; the load-form, annotation and address changes did not. The 16-key `#854` group=64 wave64 LDS limitation stays
separate and unchanged. Every pack built after the hop must be rebuilt at the
new fingerprint.

### Removal condition

Remove the pass when the #526 container creates on NVIDIA without it. That
happens when either the emitter stops producing the direct
load-to-`sub`-to-LDS-atomic dependency, or an NVIDIA driver/compiler update
accepts the unhopped body. The evidence must be a create of
`blake3=7f61193d2c0e5f22`: `NATIVE-PSO registered pso=... blake3=...` with the
hop not applied and 0 `D3D12-PSO compute failed` lines, with AMD creating the
same newly emitted body as the control
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1205-1209`,
`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1705-1708`).

A change of load form alone does not meet this condition: `rawBufferLoad.i32`
still failed (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1683-1686`).
Removing the loaded value's use does not meet it either, because that changes
what the shader computes
(`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1631-1635`).
#759 hardens the same pass (store on every path, use the atomic's type, fail
loudly) and does not remove it
(<https://github.com/Nixitov/Riptide-Native/issues/759>, accessed 2026-12-07).

## Alternatives considered

| alternative | why not |
|---|---|
| Change the load to `rawBufferLoad.i32` | Exact for untyped dwords, but NVIDIA still returns `E_OUTOFMEMORY`; reverting it also kept the installed pack valid (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1659-1690`). |
| Change the annotation to a read-write or typed buffer | The read-only annotation is not the trigger; both replacements still fail (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1626-1628`). |
| Change the address (`+0`, `+8`, `+1`) | The address is not the trigger (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1628-1630`). |
| Drop the loaded value's use | It creates, but it changes the shader's result and is not a fix (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1631-1635`). |
| Add a barrier or a non-volatile private slot | Neither flipped the failure; only the volatile store/reload did (commit `3499fd8`). |
| Write a paired-lane lowering for the 16 `#854` keys | No exact transform exists; the scoped loop is not exact and #560 forbids a best-effort change that alters observable semantics (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1446-1454`; commit `500121c`). |
| Reject or skip the PSO | The title calls for this compute PSO (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1395-1400`); run 142 creates it and 2,921 `Ms` PSOs after the hop (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1697-1717`). |

## Evidence

| claim | source |
|---|---|
| NVIDIA fails the same 6,276-byte body that AMD creates | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1203-1212` |
| The body, not the module structure, carries the failure | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1541-1557` |
| One read-only load and its use chain are the trigger | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1599-1648` |
| Load form, annotation and address are not the trigger | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1621-1632`, `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1659-1686` |
| Container, metadata and instruction mix are not the trigger | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1418-1476` |
| The hop detects, inserts and rewrites the atomic operand | `crates/riptide-shader/src/emit/workaround.rs:19-43`, `crates/riptide-shader/src/emit/workaround.rs:94-144`, `crates/riptide-shader/src/emit/workaround.rs:155-185` |
| The hop is applied to the final bitcode and declines safely | `crates/riptide-shader/src/emit/shader.rs:1041-1048` |
| The volatile store/load, the LDS atomic and the raw load survive | `crates/riptide-shader/tests/dependency_hop.rs:41-56` |
| Run 142 cleared #526 and created the `Ms` PSOs | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1697-1717`; `docs/journal.md:3515-3521` |
| The 16 keys are group=64 wave64 LDS refusals | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1383-1391`, `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1440-1454` |
| The hop runs before the wave64 support check and cannot change the wave size | `crates/riptide-shader/src/emit/mod.rs:866`, `crates/riptide-shader/src/emit/shader.rs:920-921`, `crates/riptide-shader/src/emit/shader.rs:1046-1047`, `crates/riptide-shader/src/emit/mod.rs:1195-1205` |
| The pack key includes the translator fingerprint | `crates/riptide-shader/build.rs:34-52`; `crates/riptide-shader/src/emit/mod.rs:399-428`; `crates/riptide-render/src/roots.rs:14-24`, `crates/riptide-render/src/roots.rs:37-58` |
| A stale pack is refused | `crates/riptide-loader/src/hle/native_pack.rs:94-123` |
| A fingerprint change caused 60,112 misses before rebuild | `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1231-1243` |
| The hop adds no `dx.op` call | `crates/riptide-shader/src/emit/shader.rs:1044-1045`; `docs/evidence/2026-12-07/2026-12-07-census-after-hop.md:40-57` |

## Follow-up

- #759 hardens the implementation: store immediately before the load in the
  atomic's block (or decline a multi-predecessor block), type the alloca from
  the atomic value, and return a logged error instead of the unpatched module.
  The current code picks one predecessor
  (`crates/riptide-shader/src/emit/workaround.rs:66-80`,
  `crates/riptide-shader/src/emit/workaround.rs:136`), hard-codes `i32`
  (`crates/riptide-shader/src/emit/workaround.rs:45`,
  `crates/riptide-shader/src/emit/workaround.rs:106-113`) and falls back to the
  unhopped bitcode on a failed hop
  (`crates/riptide-shader/src/emit/shader.rs:1047`). The scope is issue #759's
  (<https://github.com/Nixitov/Riptide-Native/issues/759>, accessed 2026-12-07).
- Rebuild the pack for the new fingerprint whenever the hop or any other
  `riptide-shader/src` file changes
  (`crates/riptide-shader/build.rs:9-21`,
  `crates/riptide-shader/build.rs:34-52`).
- Keep the 16 `#854` keys in issue #560's scope; the hop is not a substitute
  for the paired-lane lowering
  (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:1440-1454`).
- Re-run the removal check on an NVIDIA driver update or an emitter change
  that removes the dependency. If the check passes, delete the pass and rebuild
  the pack.

## Amendment: #759 hardening (2026-12-07)

This section records the #759 implementation and supersedes the implementation
details above; the decision to keep the hop is unchanged.

- The volatile store and load now sit together immediately before the atomic in
  the atomic's own block (`crates/riptide-shader/src/emit/workaround.rs:195-200`),
  so every path into that block executes the store before the load. The
  predecessor selection described above is gone; a multi-predecessor block is
  handled by the placement rather than declined.
- The private slot's element type comes from the atomic value and is compared
  structurally with the atomic's result type
  (`crates/riptide-shader/src/emit/workaround.rs:94-106`). An i64 atomic gets an
  i64 alloca, i64 store and i64 load; the #526 i32 case stays i32. The
  re-emission writer fixes load/store/alloca alignment at 4 bytes
  (`crates/riptide-dxil-writer/src/lib.rs:1046-1059`), so the hop carries that
  alignment (`crates/riptide-shader/src/emit/workaround.rs:156-159`).
- A recognised hop that cannot be applied or re-emitted returns a logged named
  `SHADER-HOP` error (`crates/riptide-shader/src/emit/workaround.rs:18-55`);
  `dxil_part` and `Shader::finish` propagate it instead of using the unhopped
  bytes (`crates/riptide-shader/src/emit/shader.rs:1046-1078`,
  `crates/riptide-shader/src/emit/shader.rs:566-567`,
  `crates/riptide-shader/src/emit/lower.rs:3106`,
  `crates/riptide-shader/src/emit/rect.rs:243`).
- The follow-up defects listed above are resolved. Run 142's live verification
  covered the pre-hardening placement and type; the hardened form is verified
  by the device-free tests in
  `docs/evidence/2026-12-07/2026-12-07-volatile-hop-hardening.md` and is
  **UNVERIFIED** on a device.
