# Parallel Throughput Plan

Status: superseded by docs/plans/throughput-v2.md (2026-12-05). The current
execution rules, inherited goal, evidence rules and safety constraints live in
[throughput-v2.md](throughput-v2.md). This file is the historical record of
the first parallel throughput plan; its rationale, first batch and metrics
stay below unchanged.

Historical status: approved 2026-12-03. The read-only batch was running, and
the first code task (the run harness) was on a branch. Code changes stayed on
branches until reviewed.

## Goal

Double the rate of named walls cleared per day, without weakening the evidence
rules: one live run at a time, one variable per build, a counter that proves the
mechanism fired, no fabricated GPU objects, and no game data in the repo.

## Where the time goes

The native session currently does everything for a wall: read the log, triage,
form a hypothesis, write the code, run the tests, run the title, write the
evidence, commit, and report. The live run is 10 to 60 seconds; the build and
the surrounding reasoning dominate. That work is serial by design, but most of
it does not need the live title or the GPU.

The live path cannot be parallelised: one game instance, one GPU, one global
title state, one lock. A second live session would contend and produce
ambiguous evidence. The analysis, reference reading, loader inventory, and
tooling around the live path can be parallelised.

## Division of labour

- **Native session**: the sole owner of live title runs, GPU device tests,
  title-state reverse engineering, and final integration. Serial by design.
- **Coordinator (this session)**: triage, dispatch, review, merge, watch. No
  implementation, so its context stays available for coordination.
- **Subagents**: offline, bounded, read-only or branch-scoped. Three
  concurrent for a focused batch; up to six for a broad sweep the maintainer
  asks for. Never run the game or a GPU test. Never commit to
  master. Return a report or a patch branch, not a narrative.

## Concurrency rules

1. One live game instance and one GPU test at a time. Subagents are static or
   offline only.
2. A subagent's default output is a report. Code changes require an explicit
   branch and a later coordinator merge.
3. One reviewer per batch, not one per task. Duplicate pairs get one reviewer.
4. Kill rule: a stream that produces no mergeable result after two attempts is
   stopped, and the attempt is recorded.
5. No speculative agents. Every dispatch names the wall it serves and the
   acceptance it must inform.
6. Worktrees for any branch that will carry code. The native session's working
   tree is not a subagent workspace.

## Skill routing

Subagents load process skills plus only the domain skills their task needs.
Loading five process skills for a read-only report is waste.

| Task | Skills to load |
| --- | --- |
| Plan or design | `brainstorming`, `writing-plans`, `dispatching-parallel-agents` |
| Execute a written plan | `subagent-driven-development` or `executing-plans` |
| A failing wall or test | `systematic-debugging`, `investigate-first` |
| Behaviour change | `test-driven-development`, `verification-before-completion` |
| Review | `requesting-code-review`, `receiving-code-review` |
| Narrow fix | `surgical-patch`, `lean-build` |
| Structuring or moving code | `safe-refactor`, `migration` |
| Title or reference binary | `ida-reverse` or `radare2` or `ghidra-reverse` or `binary-ninja-reverse`, `reverse-engineering` |
| Diffing two builds | `binary-diff`, `patch-diff-exploit` |
| Custom VM or bytecode | `vm-and-bytecode-reverse` |
| Symbolic challenge | `symbolic-execution-tools` |
| Evidence or docs | `docs-generator`, `antislop`, `antislop-copywriting` |
| Security/pentest skills | not applicable to the port; do not load |

## First batch (read-only)

The native session keeps the live wall: the per-thread host-call bracket for
the CPU-side `DXGI_ERROR_INVALID_CALL`. These three tasks are read-only and
must not touch the live path.

1. **Reference PSO bank** (`reference-pso-bank`). Read
   `public-v082/crates/victory-gpu/src` (`pipeline/root.rs`, `pipeline/host.rs`,
   `list.rs`). Report the console pipeline setter, the PSO bank, the `-1`
   unbind sentinel, and how a bound console PSO maps to a host PSO. Skills:
   `reverse-engineering`, `systematic-debugging`, `antislop`. Output: a report
   with file and line references, no code.
2. **Host-call bracket map** (`host-call-bracket-map`). Read
   `crates/riptide-loader/src/hle/d3d12_xs.rs` and the current evidence. List
   every host call that can transition the device to removed, the per-thread
   bracket points, and a proposed test list. Skills:
   `systematic-debugging`, `test-driven-development`,
   `verification-before-completion`. Output: a report and a test list, no code.
3. **Menu dependency map** (`menu-dependency-map`). Read
   `docs/evidence/2026-12-03/` and `crates/riptide-loader/src/hle/native_bind.rs`
   and `shader.rs`. Map the path from Game Init to the first UI draw: the 102
   PSOs, the 10,241 slot-57 calls, the draw helper, and the next three gates.
   Skills: `systematic-debugging`, `docs-generator`, `antislop`. Output: a
   dependency map, no code.

## After the batch

- The coordinator merges the three reports into one wall map and gives the
  native session the next three named gates, in order.
- The first build task after approval is the **run harness**: one command that
  runs the title with the known environment, captures the structured log,
  triages it, and emits a compact wall report (current wall, last accepted
  call, first miss/removal, counters). This is the highest-leverage speedup:
  it removes most per-wall log reading from the session.
- Then one code task per wall, in a worktree, reviewed once, validated by the
  native session on the GPU.

## Metrics

- Named walls cleared per day, from the evidence index and git log.
- Time from wall named to next wall named.
- Live runs per wall.
- Patches merged versus rejected from subagents.
- Subagent cost per merged patch.

Baseline is measured before any change; the target is 2x walls per day with no
regression in evidence quality. The plan is revisited after one week.

## Risks

- Subagent context cost can exceed the saved wall time; the kill rule and the
  three-agent cap exist for that.
- Independent analysts can reach different conclusions; the coordinator
  records the disagreement and the evidence that settles it.
- The title binary may not be reachable from a subagent; static title work
  stays with the native session unless an IDA/radare path is confirmed.
- The live path stays serial; this plan speeds the analysis around it, not the
  game itself.
