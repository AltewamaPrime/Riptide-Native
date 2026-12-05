# 0028: Record the newer-list slot 85, the type-5 copy size policy, and the present-offscreen probe

- Status: proposed 2026-12-05
- Date: 2026-12-05
- Deciders: maintainer, lead engineer
- Supersedes: -
- Related: #877, #894, #500 (`research/483-pso-gap`, head `98b828703eb850b6339a223693614ca3b2d78597`)

## Context

Three console behaviors are implemented in the loader but had no ADR. They are
independent, so each is recorded with its own decision and removal condition.

**Evidence base.** The three code sites and the evidence line ranges below are
on the open #500 branch (`research/483-pso-gap`, head `98b8287`), not on
`master` when this ADR is written. Every citation is pinned to that head. The
line numbers are rechecked when #500 lands. This ADR changes no code, default,
or evidence file.

### Slot 85

The newer console list layout shifts list slots at or above 59 by two. The
reference maps old slot 83 to `copy_texture_region_x`, so the newer slot is 85.
The title's only unknown list call is `call qword ptr [r10 + 0x2a8]` at
`game_scarlett_master.exe+0x4f4819` (`0x2a8/8 = 85`) with the shape
`(this, dst*, x, y, z, src*, source_box*, flags)`. Before the mapping, the call
fell to `List.Unknown` and returned `E_NOTIMPL`.

### Type-5 copy size

The destination of the type-5 copy is a block in a 4 KiB small-block allocator
(SBA) page. The page header at `dest & !0xfff` has magic `0x5fc0`. The table's
bucket array sits at `dest+0x890`, the page end minus `0x50`. The
zero-descriptor default is `0x100` float4s (`0x1000` bytes); it runs past the
bucket array and the page. The page-remainder count to the bucket array is
`0x89` float4s (`0x890` bytes), observed at `dest=0xdfa138720`.

The table's sentinel header at `dest` is four qwords (`0x20` bytes):
`[dest]=dest+9`, `[dest+8]=dest+8`, `[dest+0x10]=owner`, and
`[dest+0x18]=dest+0x10`. The payload starts at `dest+0x20`; the shifted copy
length to the same bucket array is `0x87` float4s (`0x870` bytes).

### Present offscreen

The present copy normally uses the title's `plane`. With
`RIPTIDE_PRESENT_OFFSCREEN` set, it uses `LAST_OFFSCREEN_TARGET` when that is
non-null and logs `PRESENT-SOURCE frame=... plane=... offscreen=... source=...`.
The gate does not change the default present path.

## Decision

1. **Slot 85 is the newer-layout `CopyTextureRegionX`.** The loader maps
   `table[85]` to a handler with the eight-argument shape above. It accepts a
   subresource destination with a subresource or placed-footprint source, maps
   both title resources to their hosts, rewrites a placed footprint's format to
   the destination's host format, transitions both resources, and calls the host
   `CopyTextureRegion`. This is a layout mapping, not an opt-in: the title calls
   the newer slot, and no old-slot fallback is provided. An unsupported location
   kind fails by name with `E_NOTIMPL`; an unreadable or foreign resource fails
   with `E_INVALIDARG`.
2. **The type-5 copy uses the page remainder, and the fixed 0x89 patch stays
   off by default.** The dynamic hook (`hle/copy_size.rs`) computes `0x89`
   float4s from the SBA page and is enabled only by
   `RIPTIDE_DYNAMIC_COPY_SIZE`. The title-image patch `av-copy-size-89`
   (`hle/image_patch.rs`, site `0x185560`, `mov eax,0x100` -> `mov eax,0x89`,
   env `RIPTIDE_PATCH_AV_COPY_SIZE`) is a separate, byte-checked fallback and is
   off by default. The sentinel header is policy, not copy payload: it is `0x20`
   bytes, the payload starts after it, and the copy to the bucket array is
   `0x87` float4s. The `0x20` shift and restore used in the runs are probes, not
   default behavior; the sentinel must be preserved or initialized before a
   shifted copy overwrites it.
3. **Present-offscreen is a diagnostic, not the present path.** The gate only
   selects the offscreen target for the present copy and logs the source when
   `RIPTIDE_PRESENT_OFFSCREEN` is set. The default remains the title's `plane`.
   The offscreen target is an alpha coverage mask: run 257 recorded
   `nonzero=4,147,200 equal=true hash=0xa374632a16076d25` with RGB 0, so the gate
   proves the copy path and does not produce a colour frame. The colour fix is
   the scene colour/UI composite, not this switch.

## Consequences

- Slot 85 executes the title's only observed call, a 256x1 buffer-to-texture
  upload. It is not a colour blit; the readbacks of `0x1062120000` and
  `0xd5cd70000` are unchanged (both are the same coverage mask), so this
  decision makes no colour claim.
- The dynamic copy-size hook and the fixed `av-copy-size-89` patch are both
  opt-in. Without either variable, the title's `0x100` float4 default and the
  known overrun remain. The ADR does not enable them.
- The `0x20` sentinel header is documented so a later default copy-size change
  does not overwrite it. The current baseline `0x89` hook still copies from
  `dest`; the `0x87` shift is a probe until the header is preserved or
  re-initialized in the title path.
- Present-offscreen stays off by default. It can make the present image
  non-zero (alpha only), which is useful for diagnosis and misleading as a
  colour result.
- Old-layout slot 83 is not mapped. A title build that calls the old layout
  fails by name at the unknown slot instead of copying the wrong region.

**Removal conditions.**

| deviation | remove when |
|---|---|
| slot 85 hardcoded newer layout | the list version is carried by the console object and the vtable is selected from it, or the title stops calling slot 85 |
| dynamic copy size and fixed `av-copy-size-89` | the title's resource descriptor carries the destination length, or the bucket array is outside the destination block; then drop both; the fixed patch also goes when the dynamic hook is default |
| present-offscreen gate | the real colour source or UI composite is wired into the present copy, so the diagnostic comparison is no longer needed |

## Alternatives considered

| alternative | why not |
|---|---|
| Leave the behavior only in the evidence notes | The three sites have different defaults and removal conditions; an ADR is the durable record the issue asks for |
| Make slot 85 opt-in or only map old slot 83 | The title calls the newer slot; opting in would leave `List.Unknown` and drop the upload, and old slot 83 is not the called layout |
| Make the dynamic copy size the default | The page remainder is a measured heuristic, not the buffer length; the descriptor does not carry the length, and the baseline hook does not preserve the `0x20` sentinel header |
| Make present-offscreen the default | It presents an alpha coverage mask with RGB 0, not the colour frame; the default plane remains the correct present source until the composite is fixed |

## Evidence

| claim | source |
|---|---|
| slot 85 is the newer-layout `CopyTextureRegionX`; old slot 83; call shape | `crates/riptide-loader/src/hle/d3d12_xs.rs:13050-13052` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/crates/riptide-loader/src/hle/d3d12_xs.rs#L13050-L13052)); `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:3398-3437` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md#L3398-L3437)) |
| the only slot-85 call is a 256x1 upload; no colour change | evidence `:3435-3445` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md#L3435-L3445)) |
| `TABLE_RESERVE=0x50`, `SENTINEL_HEADER=0x20`, page remainder `0x89`, payload `0x87` | `crates/riptide-loader/src/hle/copy_size.rs:20-26` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/crates/riptide-loader/src/hle/copy_size.rs#L20-L26)); evidence `:2849-2876` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md#L2849-L2876)); tests `the_page_remainder_is_the_type5_copy_length`, `the_type5_sentinel_header_is_four_qwords_before_the_payload` |
| fixed `av-copy-size-89` is byte-checked and off by default | `crates/riptide-loader/src/hle/image_patch.rs:32-42` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/crates/riptide-loader/src/hle/image_patch.rs#L32-L42)); test `the_av_copy_size_deviation_is_well_formed_and_off_by_default` |
| `RIPTIDE_PRESENT_OFFSCREEN` selects the offscreen source and logs `PRESENT-SOURCE` | `crates/riptide-loader/src/hle/d3d12_xs.rs:8967-8977` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/crates/riptide-loader/src/hle/d3d12_xs.rs#L8967-L8977)); evidence `:3112-3138` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md#L3112-L3138)) |
| the offscreen is an alpha coverage mask, not colour | evidence `:3112-3141` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md#L3112-L3141)), `:3398-3433` ([pinned](https://github.com/Nixitov/Riptide-Native/blob/98b828703eb850b6339a223693614ca3b2d78597/docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md#L3398-L3433)) |

## Follow-up

- Recheck every line number when #500 lands; this ADR is pinned to #500 head
  `98b8287`.
- Do not make any of the three deviations a new dependency. The slot-85 mapping
  stays the single `CopyTextureRegionX` path; the copy-size hooks stay opt-in;
  the present gate stays diagnostic.
- Update this ADR if the list layout is selected from the object, if the copy
  destination length is carried by the resource, or if the present colour
  composite lands.
