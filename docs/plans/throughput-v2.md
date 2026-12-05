# Throughput v2 — parallel execution plan

Status: **proposed** 2026-12-03. No dispatch until the maintainer approves.
This plan supersedes `docs/plans/parallel-throughput.md`. The goal, evidence
rules and safety constraints are inherited below and remain current; this
file changes how the work is executed.

## Inherited from parallel-throughput

`docs/plans/parallel-throughput.md` is superseded by this plan. Its still-true
goal, evidence rules and safety constraints are restated below without
changing them; they remain current. The historical rationale, first batch and
metrics stay in the original, which now points here.

The goal is unchanged: double the rate of named walls cleared per day without
weakening the evidence rules. ([source](parallel-throughput.md#goal))

The evidence and safety constraints are also unchanged:

- **One live run at a time.** One live game instance and one GPU test at a
  time; subagents are static or offline only. A second live session would
  contend and produce ambiguous evidence.
  ([source](parallel-throughput.md#concurrency-rules))
- **One variable per build.** Each build changes one thing, so the result is
  attributable. ([source](parallel-throughput.md#goal))
- **Evidence counter: a counter that proves the mechanism fired.** The counter
  must show it; a plausible story is not evidence.
  ([source](parallel-throughput.md#goal))
- **No fabricated GPU objects.** Fabricated GPU objects are forbidden.
  ([source](parallel-throughput.md#goal))
- **No game data in the repo.** The repository carries no game data.
  ([source](parallel-throughput.md#goal))

### Skill routing

Inherited unchanged from
[parallel-throughput.md](parallel-throughput.md#skill-routing). This is the
table `docs/agent-process.md` item 12 reads.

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

## Diagnosis

1. The native session still does the live run, the offline fix, the tests, the
   evidence and the PR. The live path is serial by design, but most of the
   surrounding work is offline and can run while the title runs.
2. The coordinator watches and merges, but does not dispatch. Unclaimed
   offline issues (#452, #461, #464, #465, #451, #462, #463, ...) sit while
   the native session is the only worker.
3. Reviews and merges are reactive. Green drafts wait for a wake instead of
   being dispatched against a wall.
4. Skills are loaded per turn but not enforced after compactions. There is no
   auditable line that proves a skill was used.
5. The watcher now works (2-minute open-board snapshot, 1-minute session
   check), so a wall start can trigger a dispatch instead of a manual scan.

## Lanes and caps

| lane | owner | work | concurrency |
| --- | --- | --- | --- |
| L live | native session | game runs, GPU/device tests, title state, final integration | 1, serial |
| O offline code | subagents | one issue or small same-file batch, isolated worktree, draft PR | 3 focused |
| R research | subagents | read-only static/title/log analysis, report only | 1 |
| T tools/CI | subagents | small independent tooling and CI changes, draft PR | 1 |
| C coordinator | this session | claims, dispatch, review, merge, watch | 1 |

Broad sweeps may go to 6 concurrent agents only with the maintainer's
approval. One reviewer per batch, not per task. A stream with no mergeable
result after two attempts is stopped and recorded.

## First wave (proposed broad wave, 4 agents)

| task | parent | worktree / branch | skills | output |
| --- | --- | --- | --- | --- |
| O1 probes | #452 | `worktrees/riptide-452-probes` / `fix/452-probes` | `systematic-debugging`, `test-driven-development`, `verification-before-completion`, `surgical-patch` | guarded title-pointer probes, hostile-pointer test, draft PR |
| O2 xmem | #461 + #465 | `worktrees/riptide-xmem-free` / `fix/xmem-free-failure` | same as O1 | one PR: rejected free leaves backing, mapping failure releases budget |
| O3 evidence CI | #464 | `worktrees/riptide-464-evidence-ci` / `ci/evidence-contract` | `verification-before-completion`, `lean-build` | strict evidence check in CI; broken index fails |
| R1 present target | new issue | read-only | `reverse-engineering`, `systematic-debugging`, `ida-reverse` or `radare2` (static), `verification-before-completion` | map the drawn format-28 target vs the presented texture from run 50 logs and static title code |

The native session keeps the live present-texture/`0x40` wall. R1 feeds it.
The two xmem bugs share `xmem.rs`, so they are one agent and one PR rather
than two colliding streams.

Deferred to a later wave: #451 and #462 (both touch `ci.yml`, colliding with
O3), #463 (loader cleanup), #453 (large refactor), #448/#450 (live), #455
(GPU reference), #454/#466 (research), #5 (design).

## Claims and worktrees

- The coordinator opens one `[claim] offline wave 1` issue with the `claim`
  label, linking #452, #461, #465, #464 and the new R1 issue, and records
  which agent owns which.
- Each subagent gets an absolute worktree path outside the native checkout and
  must print `git rev-parse --show-toplevel`; it refuses if the path is the
  native working tree. It branches from `origin/master`, never from another
  session's checkout.
- No agent runs the game, a GPU test, or commits to master. Code lands only
  through a draft PR with tests and evidence.
- Every pushed branch opens a draft PR at once with its live checklist; the
  coordinator marks ready and merges after review.

## Dispatch template

Every prompt names: parent issue, worktree and branch, exact files, acceptance
from the issue, constraints (offline only, no game/GPU, no master), the skills
to load, the evidence contract, and the report shape. The report must end with
`Loaded <skills>; behaviour changed: <one line each>` and the branch/PR, so
skill use is evidenced rather than asserted.

## Skills enforcement

- **Coordinator:** after every compaction, load `antislop`,
  `systematic-debugging`, `verification-before-completion`,
  `requesting-code-review`; for planning load `brainstorming`,
  `writing-plans`, `dispatching-parallel-agents`. Name them and one behaviour
  each changed.
- **Native session:** at the start of every wall and after every compaction,
  load `systematic-debugging`, `verification-before-completion`, and the domain
  skills the slice needs from the inherited routing table above. A title or
  reference binary gets
  `reverse-engineering` plus the disassembler in use (`ida-reverse`,
  `radare2`, `ghidra-reverse`, or `binary-ninja-reverse`); GFX10 ISA/container
  work adds `vm-and-bytecode-reverse`; behaviour changes add
  `test-driven-development`; narrow fixes add `surgical-patch`. State every
  skill and one concrete behaviour each changed in the turn report. Re-read
  `docs/agent-process.md` items 1-8.
- **Subagents:** the prompt names the skills; the report must carry the skill
  line. A report without it is rejected and the task is not credited.

`docs/agent-process.md` gains the native and subagent checkpoint as items
12-13.

## Cadence

1. When the native session starts a live run, the coordinator dispatches the
   ready offline wave.
2. The coordinator reviews and merges green PRs as they land; it does not wait
   for the whole wave.
3. The native session posts a handoff packet after each run: wall, counters,
   log path, next hypothesis, offline asks. The coordinator turns the offline
   asks into the next dispatch.
4. The watcher stays armed: session every minute, open board every two,
   active checks every five, master CI every ten.
5. Re-arm with a fresh baseline after each wake; never leave an empty or
   closed-item baseline.

## Speed levers

- Offline fixes and reference analysis run while the title runs. This is the
  main gain, because live runs are serial.
- One agent covers both xmem bugs; one PR, two tests, less overhead.
- Same-file or same-workflow tasks are deferred rather than raced.
- For a future translation batch above ~500 containers, shard the manifest
  across N offline workers with separate packs and a final `native_pack
  --merge`. Not needed for the 3 residuals.
- The native session stops writing tools, CI and formatting mid-wall when the
  coordinator can take them; it keeps the log path, counters and the live
  hypothesis.
- The run harness and triage are already mandatory; no manual log reading.

## Metrics and stop conditions

Measure walls cleared per day, offline issues closed per day, time from draft
PR to merge, live runs per wall, merged vs rejected subagent patches, and the
skill-line compliance rate.

Stop a stream when it collides with another stream, needs the game/GPU, cannot
produce a mergeable result after two attempts, or its evidence cannot be
checked from the PR. The live path stays serial; this plan speeds the work
around it, not the game itself.
