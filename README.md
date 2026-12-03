# Riptide Native

A native PC renderer for **an Xbox Series title (build 1.0.2.1)**, built by executing the
title's GPU command stream through a renderer we control, with shaders and pipeline state
compiled ahead of time, instead of translating every D3D12 call per frame.

[![CI](https://github.com/Nixitov/Riptide-Native/actions/workflows/ci.yml/badge.svg)](https://github.com/Nixitov/Riptide-Native/actions/workflows/ci.yml)
[![Issues](https://img.shields.io/github/issues/Nixitov/Riptide-Native)](https://github.com/Nixitov/Riptide-Native/issues)
[![Pull requests](https://img.shields.io/github/issues-pr/Nixitov/Riptide-Native)](https://github.com/Nixitov/Riptide-Native/pulls)
[![Contributors](https://img.shields.io/github/contributors/Nixitov/Riptide-Native)](https://github.com/Nixitov/Riptide-Native/graphs/contributors)
[![Last commit](https://img.shields.io/github/last-commit/Nixitov/Riptide-Native)](https://github.com/Nixitov/Riptide-Native/commits/master)
[![License](https://img.shields.io/github/license/Nixitov/Riptide-Native)](LICENSE)

> **Status: N0 complete; nothing renders yet.** The title boots with our loader and
> creates its own host `ID3D12Device`, real queues, fences, allocators, command lists,
> descriptor heaps and resources. The generated progress panel below records the
> current PSO/draw/present counts and the next wall.

<!-- progress:start -->
![Riptide Native progress](docs/status.svg)

**1/7 milestones done** — 3 partial, 3 not started. PSOs: 53; draws: 0; presents: 0; tests: not measured. Snapshot: 2026-12-03.
Details: N0: boot · real device and queues; N1: page model · budget conformance; N2: page-pool registration · overlap contract; N3: 53 PSOs · 3 containers rebuilt · storage read.
<!-- progress:end -->

This is **not** a fork of the Riptide translator. It is the successor project the
translator's measurements argue for. The translator stays where it is; this repository
starts from zero at N0.

**Live:** [issues](https://github.com/Nixitov/Riptide-Native/issues) ·
[pull requests](https://github.com/Nixitov/Riptide-Native/pulls) ·
[work board #12](https://github.com/Nixitov/Riptide-Native/issues/12) ·
[good first issues](https://github.com/Nixitov/Riptide-Native/issues?q=is%3Aissue+is%3Aopen+label%3A%22good+first+issue%22)

<!-- dashboard:start -->
### Last 7 days (2026-11-26..2026-12-03)

**Merged PRs: 134** · **Closed issues: 227**

**Merged PRs**
- [#382 feat(progress): render descriptive sub-signals under milestones (#360)](https://github.com/Nixitov/Riptide-Native/pull/382)
- [#385 feat(render): build pipelines from shader packs](https://github.com/Nixitov/Riptide-Native/pull/385)
- [#377 test(render): real swapchain present harness with back-buffer readback](https://github.com/Nixitov/Riptide-Native/pull/377)
- [#380 docs: add compaction-surviving agent process checklist (#372)](https://github.com/Nixitov/Riptide-Native/pull/380)
- [#378 docs: add N4/N5 ahead-of-time plan (submit, draw, present)](https://github.com/Nixitov/Riptide-Native/pull/378)
- [#376 test(render): standalone triangle draw with readback on a real device](https://github.com/Nixitov/Riptide-Native/pull/376)
- [#375 feat(render): validate PresentX packets with a fake backend](https://github.com/Nixitov/Riptide-Native/pull/375)
- [#361 test(render): dispatch a synthetic compute PSO and read back its UAV](https://github.com/Nixitov/Riptide-Native/pull/361)
- [#359 test(texture): independent Mesa 3D oracle for volume SW_4KB_S](https://github.com/Nixitov/Riptide-Native/pull/359)
- [#358 feat(verify): check compute PSV0 against the module's declarations](https://github.com/Nixitov/Riptide-Native/pull/358)
- _... and 124 more._

**Closed issues**
- [#360 Feat: measured sub-signals under partial milestones in the README panel](https://github.com/Nixitov/Riptide-Native/issues/360)
- [#379 \[claim\] docs: agent process checklist for compaction survival (#372)](https://github.com/Nixitov/Riptide-Native/issues/379)
- [#386 \[claim\] pack-backed PipelineSource for the PSO builder](https://github.com/Nixitov/Riptide-Native/issues/386)
- [#374 \[claim\] Pack-backed PipelineSource for the PSO builder (#365)](https://github.com/Nixitov/Riptide-Native/issues/374)
- [#365 Feat: pack-backed PipelineSource for the PSO builder (N3)](https://github.com/Nixitov/Riptide-Native/issues/365)
- [#363 Test: real swapchain + clear + present harness with back-buffer readback (N5)](https://github.com/Nixitov/Riptide-Native/issues/363)
- [#372 Docs: agent process checklist that survives context compaction (skills unload on summarise)](https://github.com/Nixitov/Riptide-Native/issues/372)
- [#362 Research: ahead-of-time build plan for submit -> draw -> present (N4/N5)](https://github.com/Nixitov/Riptide-Native/issues/362)
- [#366 Test: standalone triangle draw with readback, no title (N4)](https://github.com/Nixitov/Riptide-Native/issues/366)
- [#364 Feat: PresentX packet parse + plane-to-back-buffer mapping (fake backend) (N5)](https://github.com/Nixitov/Riptide-Native/issues/364)
- _... and 217 more._
<!-- dashboard:end -->

## The pipeline

```mermaid
flowchart LR
  A[Boot / loader] --> B[Device, queues, fences]
  B --> C[Descriptors & resources]
  C --> D[Shaders & PSOs]
  D --> E[Command lists & submit]
  E --> F[First draw]
  F --> G[Swapchain & present]

  classDef done fill:#1f883d,color:#fff,stroke:#1f883d;
  classDef active fill:#9a6700,color:#fff,stroke:#9a6700;
  classDef todo fill:#57606a,color:#fff,stroke:#57606a;
  class A,B done;
  class C,D,E active;
  class F,G todo;
```

## Shader chain (current frontier)

```mermaid
flowchart LR
  S[Console DXBC / XDAT] --> R[LLVM 3.7 reader]
  R --> T[Typed module]
  T --> W[DXIL 3.7 writer #91]
  W --> P[Host-valid 49th PSO]

  classDef done fill:#1f883d,color:#fff,stroke:#1f883d;
  classDef active fill:#9a6700,color:#fff,stroke:#9a6700;
  classDef blocked fill:#cf222e,color:#fff,stroke:#cf222e;
  class S,R done;
  class T active;
  class W,P blocked;
```

| wall | issue | state |
|---|---|---|
| LLVM 3.7 bitstream reader | #77 | **done** — the real 24,804-byte module parses end to end |
| typed module (types, constants, functions, `!dx.*`) | #77 | **active** |
| generic DXIL 3.7 writer | #91 | **open for a contributor** |
| record / indirect / census modules | #100, #97, #99 | **merged**, ready to wire |
| first `ExecuteCommandLists` | #56 | **blocked** on the writer |
| first draw | — | after the submit |

## Progress

The progress panel above is generated from [`docs/STATUS.md`](docs/STATUS.md). The
detailed milestone acceptance criteria and evidence remain in [`docs/PLAN.md`](docs/PLAN.md)
and [`docs/STATUS.md`](docs/STATUS.md); the 7-day activity block below is generated from
GitHub. Nothing in this README is a hand-maintained counter.

## How to help

- Read the pinned **[work board #12](https://github.com/Nixitov/Riptide-Native/issues/12)**.
- Every slice is **claimed first**: a `[claim]` issue with the `claim` label, owner, scope,
  files, acceptance and a stop condition. Check the claims before starting.
- Good offline first tasks: the parser, cache and barrier modules; the writer port (#91)
  is the big one.
- No game files, no derived binaries, no assets; no DRM circumvention.

Contributors so far: [@Quat3rnion](https://github.com/Quat3rnion),
[@AltewamaPrime](https://github.com/AltewamaPrime).

## What this is not

- Not a game distribution. The user supplies their own copy of the title. No game
  files, game-derived binaries or assets are in this tree, ever.
- Not a DRM circumvention tool. Nothing here breaks copy protection.
- Not affiliated with or endorsed by Rockstar Games or Take-Two Interactive.

## The thesis

At the translator layer we measured a hard wall: 12.0 fps median at 1440p internal
with ray tracing on, ~5,800-6,800 draws, an 83-110 ms frame, ~80-100 ms of it our CPU
work, and ~81% of that CPU work in descriptor-table construction (13.9 us per draw,
8.2 us of it view resolution). Deferred list translation, caching, detiling, wave64
folding and fault-cap tuning are already in and measured. The translator cannot join
what the title did not issue next to each other, and cannot stop rebuilding tables
whose format it does not own.

The native path removes that work by construction: decode the console command stream,
own the page and ring heap layout, compile the shaders and pipeline state offline into
a content-addressed pack, and replay the frame through our own D3D12 renderer.

## Repository map

| path | what it is |
|---|---|
| `NEXT.md` | the current milestone, the one next action, its acceptance, last three results |
| `docs/STATUS.md` | the scoreboard: done / in progress / blocked, each with evidence |
| `docs/PLAN.md` | milestones N0-N6: question, acceptance, evidence, dependencies |
| `docs/ARCHITECTURE.md` | components, ownership, data flow from title call to GPU |
| `docs/journal.md` | append-only record of what was tried, measured, rejected |
| `docs/decisions/` | architecture decision records (ADRs) |
| `docs/evidence/` | logs and screenshots by date, each with the command that made it |
| `docs/plans/` | slice plans, including the shader writer/converter split |
| `CONTRIBUTING.md` | how to build, how to pick a task, the evidence rule |
| `PROCESS.md` | the claim protocol, the run rule, the no-blocking-dialog rule |

## Reading order

1. `NEXT.md` - resume here after a context reset.
2. `docs/STATUS.md` - what is actually done.
3. `docs/PLAN.md` - where the project is going.
4. `docs/ARCHITECTURE.md` - how the parts fit.
5. `docs/journal.md` - why the current design exists.

## Mirrors

GitHub is the primary copy. Every push to `master` is mirrored to
[Codeberg](https://codeberg.org/nixito/Riptide-Native) by
`.github/workflows/mirror-codeberg.yml`, so there is a second copy in a different
jurisdiction that is current to the last push. Issues are not mirrored by git;
file them on GitHub.

## Licence

GPL-3.0-or-later. We reuse GPL-3.0 code from the Riptide/foxhound lineage (loader,
memory model, detiling, capture/replay); see `docs/decisions/0001-reuse-or-rewrite.md`.
Ported files and their upstream commits are listed in `NOTICE`.
