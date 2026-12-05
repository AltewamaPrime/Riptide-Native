# Agent process checklist

This file is repo-backed so it survives context compaction. Re-read it at the start of
every slice; the conversation summary is not a substitute for it.

1. **Load the matching skill before a risky step.** `systematic-debugging` for a wall
   or failure, `test-driven-development` for behaviour, `verification-before-completion`
   before a completion claim.
2. **After any context summary/compaction**, reload the skills for the current slice
   before continuing.
3. **Failing test first** for behaviour: name the command, the failure and the red test
   before the fix.
4. **Verify the instrument before the hypothesis.** Check the log/counter that proves
   the mechanism fired; do not infer a cause from a plausible story.

   **A capped or sampled log cannot prove absence.** Any claim of the form "X never
   happens" must rest on an uncapped aggregate counter (count, total bytes, histogram)
   over the whole window, not on the absence of lines in a capped trace. When a
   per-request log is capped, record the cap, and keep the aggregate alongside it.

   **Worked example.** Run 486 (`86ac9a9`) logged a per-request DStorage trace capped at
   256 lines; the first 256 requests totaled 1.87 MB (largest 29 KB), and the cap, not
   the title, produced the acceptance "the world/content read is never issued". Run 487
   (`083bf99`), a 120 s default capture with uncapped aggregates, withdrew that
   conclusion with 9,767 DStorage requests / 407.6 MB (largest 18.4 MB), 24,267 plain
   `ReadFile` reads and 7,275 placed resources. Both are recorded in
   [`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md`](https://github.com/Nixitov/Riptide-Native/blob/083bf99670a4df65c760937c780c84d410844fc2/docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md)
   on `upstream/research/483-pso-gap`; Run 486 is kept and the correction is appended.
5. **No completion claim without the checks**: the named counter, fence/removal state,
   the specific breakpoint gone, or the focused test plus the full suite.
6. **Evidence with the command.** A number without a command is an opinion; put the
   command and output in the commit/PR or `docs/evidence/`.
7. **State which skill was loaded and one concrete behaviour it changed** in the turn
   report, so "we used a skill" is evidenced rather than asserted.
8. **The coordinating session reloads its own slice's skills too.** After a compaction
   it loads `antislop`, `systematic-debugging`, `verification-before-completion` and
   `requesting-code-review`, names them, and says which behaviour each changed. Review
   stays inline by default. A contributor PR gets a reviewer subagent only when it is
   large (over about 400 changed lines), touches the PE, loader or security boundary,
   or its evidence cannot be checked from the PR text. A duplicate pair gets one
   reviewer, not one per PR.
9. **Fetch before you read or branch.** The working tree can be behind `origin/master`
   by docs commits, so `git fetch origin master` at the start of a slice. If the tree
   is dirty, commit your own work first and rebase after; never rebase over uncommitted
   changes. Plans and evidence are read from `origin/master` when the checkout is
   behind, and subagents are given the `origin/master` path or a clone of it.
10. **Every pushed branch opens a draft PR at once.** A branch without a PR produces
    GitHub's compare prompt and is invisible on the board. Open the draft with its live
    checklist, mark it ready only after the checklist passes, and delete the branch
    after merge or cherry-pick.
11. **Subagents get an absolute worktree path and verify it.** The shared checkout is
    read-only for them. Before the first edit, print `git rev-parse --show-toplevel` and
    refuse if it is the native working tree. The coordinator provides the path; no
    subagent branches from a checkout another session is using.
12. **The native session reloads its wall skills every turn after a compaction.** Load
    `systematic-debugging`, `verification-before-completion`, and the domain skills the
    slice needs from the routing table in `docs/plans/throughput-v2.md`: a title or
    reference binary gets `reverse-engineering` plus the disassembler in use
    (`ida-reverse`, `radare2`, `ghidra-reverse`, or `binary-ninja-reverse`); GFX10
    ISA/container work adds `vm-and-bytecode-reverse`; a behaviour change adds
    `test-driven-development`; a narrow fix adds `surgical-patch`. State every skill and
    one concrete behaviour each changed in the turn report. The live lane is not
    exempt; the coordinator checks the line.
13. **Subagent reports carry the skill line and the worktree proof.** Every prompt names
    the skills; the report ends with `Loaded <skills>; behaviour changed: ...` and the
    absolute worktree path with `git rev-parse --show-toplevel`. A report without both is
    rejected and the task is not credited.
14. **Offline work runs in parallel with the live wall.** The coordinator dispatches the
    wave in `docs/plans/throughput-v2.md` when the native session starts a run: three
    focused agents, broad waves only on the maintainer's word, one reviewer per batch,
    and green PRs merged as they land rather than at the end of the wave.
