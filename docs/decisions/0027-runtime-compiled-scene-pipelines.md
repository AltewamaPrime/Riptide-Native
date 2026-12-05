# 0027: Runtime translation of the runtime-compiled scene pipelines

- Status: proposed
- Date: 2026-12-05
- Deciders: maintainer, lead engineer
- Supersedes: -

## Context

The title does not render its scene/menu content. The evidence localizes the
gate to console slot-57 `CreateGraphicsPipelineStateX`, the title's continuous,
runtime-compiled graphics-pipeline path:

- ~13,340 slot-57 creation calls in 90 s; ~26 PSO creations/frame;
  `pso=60735` over 2,284 presents (`docs/evidence/2026-12-03/...`, Run 449-454,
  `resources` in the run-wall reports).
- Every slot-57 call currently returns `E_NOTIMPL` (no host PSO).
- The code corpus does not converge: distinct `(VS,PS)` blake3 pairs grow ~1:1
  late (`dU/dT` 0.93-0.99), VS blobs up to 31 KB; runs truncate at
  `0xC0000374` before any plateau.
- The title creates 2,930 `stage=Ms` PSOs but never binds one and never
  dispatches mesh (`MESH-BIND=0`, 0 `DrawMeshTasks` over 2,284 presents), and
  never prints its own `Game State` marker. The frame is ~10 UI draws plus an
  opaque near-black overlay (Runs 451/456).

Consequently an offline pack cannot cover the scene pipelines: the corpus is
non-converging, so there is no finite set to pre-translate. The only way to
create these pipelines correctly is to translate the console code when the
title asks for it. The existing translator (`riptide-shader`) already does this
offline; the restriction at issue is **when** it runs, not its capability.
`UNVERIFIED`: whether a smaller translator correctness defect (see below)
already explains the black, making a rule change unnecessary.

## Decision (proposed)

Relax "no runtime shader translation" to permit an opt-in, cached runtime
translation path for slot-57 console pipelines: translate each `(VS,PS)` pair on
first use, create the host PSO, and memoize by the code hash (persisted to a
temp cache, never the repo). Default stays off; the existing offline pack path
is unchanged.

## Alternatives considered

| alternative | why not |
|---|---|
| Offline pack of the full slot-57 corpus | corpus non-converging (~1:1 new code late); no finite set; also the standing rule excludes it |
| Blind reuse of the cached host PSO | crashes: C++ EH `0xe06d7363` after 2 presents (Run 443); wrong pipelines are used |
| **Fix the translator input swizzle (`.z` vs `.y`) and rebuild the pack** | **investigated offline, not confirmed.** The translated input signature declares `COLOR1` used `xyzw` (mask 15) and the DXIL reads component 2 (`.z`); no offline artifact (the gfx/stream dumps are host DXIL, not the console container) shows a `.y` read, so it cannot be confirmed or ruled out offline. Needs the console container at runtime, which is outside small offline analysis. |
| Fabricate/stub a PSO per call | violates "nothing fabricates a PSO"; wrong pipeline use is fatal |
| Hybrid translate-on-first-use + temp cache | still runtime translation, but bounded and cacheable; a narrower form of the proposed change |

## Evidence

| claim | source |
|---|---|
| slot-57 is continuous, ~26 PSOs/frame, 60,735 PSOs / 2,284 presents | Run 454 wall report (`pso=60735 presents=2284`) |
| corpus non-converging, ~1:1 new code late | Run 449 `SCENE`/`RIPTIDE_PSO57_DISTINCT` log |
| all slot-57 calls return E_NOTIMPL | `crates/riptide-loader/src/hle/d3d12_xs.rs` `create_graphics_pipeline_state_x_inner` |
| 2,930 Ms PSOs, 0 binds, 0 mesh dispatch | Runs 453-455, `RIPTIDE_MESH_BIND` |
| frame is opaque near-black | Runs 451/456 (`rgb_nonzero=0`; PS `saturate(COLOR0*TEXCOORD1+TEXCOORD0)` with blocks 0/1) |
| existing translator already translates console shaders | `crates/riptide-shader` |

## Risks

- Performance: translating while the title creates pipelines adds CPU cost to
  an already load-bound process (it creates ~26 PSOs/frame).
- Correctness/crash: runtime translation must be deterministic and cache-hit
  stable; a wrong pipeline is fatal (Run 443), so per-shader validation matters.
- Executing generated code at runtime (same translator as offline, but a live
  attack surface).
- Scope: this is a large change for a draft PR (#500); it should be a separate,
  opt-in decision with its own gates.
- Still complies with "no game data in the repo": translation reads title
  memory; caches live in temp.

## Follow-up

1. Swizzle lead investigated offline (`README`/Run 457): the scene VS input
   signature declares `COLOR1` used `xyzw` (mask 15) and the DXIL reads
   component 2; the console container is not in the offline dumps (they are host
   DXIL), so a `.y` read can be neither confirmed nor ruled out without a runtime
   console dump. It is not a confirmed offline fix.
2. Because no offline correctness fix is confirmed, the remaining path is to
   obtain the console containers (a bounded runtime dump) and either prove the
   swizzle or accept this ADR and implement the opt-in cached runtime
   translation path.
