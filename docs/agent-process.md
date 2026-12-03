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
5. **No completion claim without the checks**: the named counter, fence/removal state,
   the specific breakpoint gone, or the focused test plus the full suite.
6. **Evidence with the command.** A number without a command is an opinion; put the
   command and output in the commit/PR or `docs/evidence/`.
7. **State which skill was loaded and one concrete behaviour it changed** in the turn
   report, so "we used a skill" is evidenced rather than asserted.
