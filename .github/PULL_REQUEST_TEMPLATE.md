## What this changes
<!-- One logical change: name the single variable or single module (CONTRIBUTING.md "Code style", "Commits"). -->
Closes #NNN

## Evidence
<!-- CONTRIBUTING.md "Evidence discipline": commit hash, log path + exact command and date, or file:line. -->
- Evidence:

## Verification
<!-- docs/agent-process.md 5-6: the exact command and its output. -->
- Command:
- Result:

## Checklist
- [ ] Frozen paths untouched: `crates/riptide-loader/src/hle/d3d12_xs.rs`, `crates/riptide-loader/src/hle/d3d12_xs/`, `crates/riptide-loader/src/hle/xgameruntime.rs`, `crates/riptide-loader/examples/run.rs`, `crates/riptide-loader/src/hle/native_bind.rs`; if one must change, this PR says why (CONTRIBUTING.md "Picking a task").
- [ ] If `docs/STATUS.md` changed, `tools/dashboard.py`, `tools/status-refresh.py` and `tools/progress.py` were re-run and `README.md` / `docs/status.svg` committed (CONTRIBUTING.md "Before you mark a PR ready").
- [ ] If `tools/` changed, the matching self-test was run and its output is under Evidence (docs/agent-process.md 5).
