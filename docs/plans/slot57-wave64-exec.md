# Slot-57 64-lane EXEC / WQM / ballot on a 32-lane host

Status: scoping document, no code. Offline only. The opaque-lane-mask class is
the single largest wall: **5,821 / 11,331 = 51.4 %** of the unique slot-57
shaders (measured, Run 505). This document states what a console-wave-
preserving lowering would have to do, what is unsound today, the smallest
sound subset worth trying first, how to test it without a GPU, and what must
be true for the whole class.

All numbers are labelled **(measured)** when they come from a corpus run or a
census of the dump, and **(estimated)** when derived from other numbers.

## 1. Why this class

Measured, Run 505 (whole corpus, 11,331 unique shaders):

| mask def | shaders |
|---|---|
| `s_wqm_b64` | 3,755 |
| `s_mov_b64` | 1,146 |
| `s_and_b64` | 330 |
| `s_andn2_b64` | 244 |
| `s_and_saveexec_b64` | 194 |
| `s_buffer_load_dwordx2` | 12 |
| `s_load_dwordx4` | 10 |
| `s_mov_b32` | 5 |

| use (block terminator) | shaders |
|---|---|
| `s_cbranch_execz` | 3,954 |
| `s_endpgm` (in-block use not resolved) | 867 |
| `s_cbranch_vccz` | 741 |
| `v_mul_f32` | 47 |
| `s_cbranch_vccnz` | 29 |
| `s_cbranch_scc0` | 23 |
| `image_store` | 8 |

5,696 of the 5,821 had a parsed last def. 83 % are branch/exec conditions,
~1 % data. The top exact shapes (def | read pair | use) are measured:

| shape | shaders |
|---|---|
| `s_wqm_b64 | S(12),S(13) | s_cbranch_execz` | 2,065 |
| `s_wqm_b64 | EXEC | s_cbranch_execz` | 594 |
| `s_wqm_b64 | EXEC | s_cbranch_vccz` | 418 |
| `s_wqm_b64 | EXEC | s_endpgm` | 381 |
| `s_mov_b64 | S(10),S(11) | s_cbranch_execz` | 315 |
| `s_mov_b64 | S(10),S(11) | s_endpgm` | 279 |
| `s_wqm_b64 | S(10),S(11) | s_cbranch_execz` | 258 |
| `s_andn2_b64 | S(10),S(11),VCC | s_endpgm` | 193 |
| `s_mov_b64 | S(14),S(15) | s_cbranch_vccz` | 124 |

There is no `v_mbcnt` / `s_mbcnt` / `s_ff1` lane-id form in the census: these
are execution masks, not lane indices.

## 2. The console model

One console wave is **64 lanes**. `EXEC` is a 64-bit mask. `s_wqm_b64`
replaces each quad (lanes 4k..4k+3) with all 4 lanes if any was set. A ballot
is a 64-bit mask over the 64 lanes. A branch on a mask (`s_cbranch_execz`,
`s_cbranch_vccz`) is taken by the whole 64-lane wave.

Today slot-57 Ps/Vs run with `console_lanes = false`: the host wave is 32
lanes, the standard D3D12 wave. `WaveSize(64)` is emitted only for compute
programs with wave operations (`HostShader::wave_ops`). The pixel/vertex
lowering therefore reads a 64-bit console mask as if it were a host 32-bit
mask.

## 3. The exact transform (two host waves)

Write the console masks as `M = (M_lo, M_hi)` (bits 0..31 and 32..63).

- Host wave 0 carries console lanes 0..31: `EXEC_0 = M_lo`.
- Host wave 1 carries console lanes 32..63: `EXEC_1 = M_hi`.
- Per-half WQM: `wqm(M)_0 = wqm32(M_lo)`, `wqm(M)_1 = wqm32(M_hi)`; a quad
  never crosses the half boundary (quads are 4 lanes, and 32 is a multiple of
  4), so the per-half WQM is exact.
- Per-half ballot: `ballot(M)_0 = ballot32(M_lo)`, `ballot(M)_1 =
  ballot32(M_hi)`; the console ballot is the concatenation `(lo, hi)`.
- Branch on "any lane set": `any(M) = any32(M_lo) || any32(M_hi)`.
- Counts (`s_bcnt1`, `s_ff1`): per-half values are local; a console-wide count
  is `bcnt(M_lo) + bcnt(M_hi)` and a console-wide `ff1` is `ff1(M_lo)` if
  non-zero else `32 + ff1(M_hi)`.

The hard part is not the per-half mask algebra; it is the **branch**. The
console takes a 64-lane branch once. The two host waves are independent
hardware waves (a pixel/vertex draw launches many waves; there is no
cross-wave shared memory or barrier in a pixel or vertex shader). Wave 0
cannot observe wave 1's `any32(M_hi)` to compute the console's OR.

## 4. What is unsound today, and why

- `lower.rs` `Lower::atom`, the `Atom::Opaque` arm with `console_lanes`: it
  reads the mask's dwords as a number and tests the lane's bit
  (`Lower::lane_bit`). This is exact only when the host wave is the console
  wave. With a 32-lane host and a 64-bit mask, lanes 32..63 are another host
  wave's lanes, so the bit test is wrong for one half.
- `lower.rs` `Lower::atom`, the `Atom::Opaque(_) => Err("an opaque lane mask")`
  arm (the non-console path): the refusal; this is the 5,821.
- `structure.rs` `Bools::mask` creates `Atom::Opaque(k.0)` when it cannot see
  into a mask (a save/restore of EXEC, a loaded mask, a mask built from
  scalars). That is correct; the lowering is where the model is missing.
- `lower.rs` pair mode (`Lower::wave_base`, `Lower::halves`, `Lower::pairs`,
  `Lower::pair_high`) is the existing two-pass loop that runs a console wave64
  program on 32-lane host waves. It rejoins through **LDS** (a waves' counter
  at `wave_base`) and is built for `StageIo::Cs` only (compute programs).
  Pixel and vertex programs do not have LDS or a barrier, so the same rejoin
  is unavailable to them.
- `Atom::Quad(_) => Ok(true)` is a documented approximation for "some lane of
  the quad", not a 64-bit mask model.

## 5. The minimal sound subset worth trying first

From the Run 505 table (measured), the largest **per-half** shape is
`s_wqm_b64` of the **current EXEC** used as a branch:

- `s_wqm_b64 | EXEC | s_cbranch_execz` 594
- `s_wqm_b64 | EXEC | s_cbranch_vccz` 418
- (`s_wqm_b64 | EXEC | s_endpgm` 381 is a block end, not a branch)

`wqm(EXEC)` is non-empty iff `EXEC` is non-empty, so a branch on it is exactly
the host wave's own "any lane active" predicate; each host wave can evaluate
it without the other half. Expected share of the 5,821: **1,012 / 5,821 =
17.4 %** (numerator measured, percentage arithmetic). If the `s_endpgm` EXEC
shapes are added, 1,393 / 5,821 = 23.9 % (estimated: the in-block use is not
resolved).

Not in the subset: `s_wqm_b64 | S(12),S(13)` (2,065) and the `s_mov_b64` /
`s_and*` saved-mask shapes, because their upper lanes belong to the other host
wave and the branch needs the cross-half OR. The `s_mov_b64` count (1,146) is
measured, but how many copy the current EXEC rather than another saved mask is
**not** separated yet (estimated to be a minority; the read pairs vary).

## 6. The test that would prove correctness without a GPU

1. **Mask algebra unit test.** For all 64-bit masks `M`: `wqm(M) ==
   (wqm32(M_lo), wqm32(M_hi))`, `any(wqm(M)) == any(M)`, and the per-half
   `bcnt`/`ff1` combine as in section 3.
2. **Two-wave interpreter test.** Take a captured shader from the subset and
   run its IR twice: once in a 64-lane console model and once in two 32-lane
   host halves (with the per-half branch). Compare, lane by lane, the branch
   decision, the EXEC after each section, and every exported value. The test
   fails if any lane differs. This is the direct replacement for a GPU run.
3. **The existing `tools/dxil-validate.ps1` is necessary but not sufficient**:
   it validates the DXIL module, not the lane semantics.

## 7. The runtime observation that would catch a wrong lowering

A wrong branch makes a section run or be skipped for one half of a console
wave. On the title that shows as a wrong export or a wrong draw/present count
for the affected PSO: compare the present's `nonzero` pixels (or its hash) and
the draw/dispatch tally for that PSO against a reference (a console trace, or
a host run that preserves the console wave). A validator cannot see it: the
module is well formed; the lane mask's width is not in it.

## 8. What must be true for the full class to be safe

- Every mask use is either **per-half** (the current EXEC or a ballot within a
  half, with no cross-half reduction) or the host runs the program as a
  **64-lane wave** (`WaveSize(64)` for Ps/Vs, supported by the GPU).
- Saved masks are split per half; the halves are recombined only where a
  cross-wave barrier exists (compute LDS; not Ps/Vs).
- The quad mapping (lanes 4k..4k+3) is preserved across the halves.
- The branch, EXEC and exported values are identical lane-by-lane to the
  64-lane console model (section 6).
- If the host GPU does not support wave64 for the stage, the cross-half
  branch cannot be reproduced and the class must stay a named refusal.

## 9. Run 511: the minimal subset was implemented, and it converts 0

The subset in section 5 was implemented as the `s_wqm_b64 exec, exec` shape on
a record the assembler marks wave32 (`sop`, `branch` in `structure.rs`): a
direct `s_cbranch_execz` on the written EXEC takes the EXEC before the wqm,
which has the same emptiness. Saved-mask WQM, ballots and a non-EXEC
destination or source keep the refusal.

Result: **0 shaders convert, 0 regress**, and the opaque class falls
1,818 -> 1,471 (-347). The reason is that no shader in the corpus branches
**directly** on the wqm result (the scan found 0); every `s_wqm_b64 exec, exec`
is followed by a compare that narrows EXEC/VCC, and the same shader later hits a
saved-mask restore or a mask-as-data use. The 347 records move to the next wall
(lane mask read as data +158, 16-bit input read +113, descriptor outside the
heaps +60, `s_pack_hh` +6, compressed export +4, ...). The narrowed forms are
not covered by the emptiness identity and stay under the documented
`Atom::Quad` approximation; they convert nothing. The next single variable is
the saved-mask restore class, not a wider wqm.

Full numbers: `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md`
(Run 511).
