# Process

Read this and `NEXT.md` at the start of every turn. They are the memory that survives a
compaction.

## Decisions

1. **Never use a blocking question dialog.** Do not use the `question` tool or an
   OpenChamber answer page to ask the maintainer. A dialog stopped this project for hours
   while the maintainer slept.
2. **A decision that needs a human goes in `docs/REQUESTS.md`.** Each block has the
   question, the options, the recommendation, what each option costs, and what happens if
   no answer arrives - usually "take the recommendation, labelled".
3. **Take reversible, cheap recommendations.** When the recommended option is reversible
   and cheap, do it, label it (`DECISION-DEFAULT` in the log and a line in
   `docs/REQUESTS.md`), and continue. The maintainer overrides later; they do not unblock
   the work at 4am.
4. **No silent choices.** A default is written down and named, never implied.

## Launching and data

- One title instance. Check `public-v082/tools/game.lock`; create it new; never remove
  another tool's lock.
- Launch only through `tools/run-bounded.ps1`.
- No game files, game-derived binaries or assets in this repository. The title path is
  supplied at runtime.
- No DRM circumvention.
