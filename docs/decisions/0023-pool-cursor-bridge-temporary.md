# 0023: The pool cursor registration bridge is a named temporary deviation

- Status: accepted as temporary (2026-12-02, after run 82)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0003/0004 (N2 un-parked), ADR 0021, #13, #45, follow-up claim

## Context

The title registers its trace-range mapping callback through `0x5c8f990` and keeps the
live range struct on the stack of `0x247ad10`; it makes no XMem mapping call between the
registration and the assert. The default loader path therefore uses a software `int3`
bridge at `0x5c8f990` to reach the live struct and calls the title callback from
`xmem::map_pool_range`. Run 82 passed the trace wall this way with no
`RIPTIDE_POOL_DISPATCH` flag.

This bridge is not the permanent design. It is a trap in title code, not the real
registration/mapping path, and a second dispatch would trip the callback's own overflow
check.

## Decision

Keep the `0x5c8f990` bridge as a **named temporary deviation** until the title's
registration path is reached without a trap. The dispatcher remains in `xmem`; no new
feature may depend on the bridge. A follow-up claim removes it.

## Consequences

- The default-on run 82/86 evidence is valid for the bridge as it stands.
- The bridge must be removed before the N2 milestone closes.
- The follow-up claim records the removal; the next slice is the post-DXGI throw site.
