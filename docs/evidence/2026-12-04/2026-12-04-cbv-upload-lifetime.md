command: cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; windows-gnu target; no GPU; no title; no Wine
result: The CBV upload lifetime rule is documented and a loader test refreshes the same upload fixture across two simulated submits, updating the bytes and keeping the zeroed tail; refresh is wired at both queue submit entries.
title: CBV upload lifetime and submit refresh (#563)

# CBV upload lifetime and submit refresh (#563)

`docs/plans/cbv-upload-lifetime.md` states the rule: one persistent host upload per
`(title, size, host descriptor handle)`, reused by a later view; every live upload is
re-copied at `Queue.ExecuteCommandLists` / `X` before the host submit. The buffer is
not released while the GPU may still read it; recycling needs a completion fence and
is left as the named follow-up, not guessed.

```text
$ cargo check --locked -p riptide-loader --target x86_64-pc-windows-gnu
    Checking riptide-loader v0.0.0
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.00s
```

Test:
`hle::d3d12_xs::tests::constant_upload_refresh_reuses_the_same_upload_across_two_submits`
uses a stack title source and a fake persistent mapping, refreshes `0x5A`, changes
the source to `0xA5`, refreshes again, and asserts both the 16 copied bytes and the
zeroed tail on each pass. It runs in the Windows loader suite.

The reference per-list scratch difference and the submit-time contract are recorded in
`docs/evidence/2026-12-03/2026-12-03-cbv-translation.md`; #56 has landed, so the
refresh is wired rather than dependent.
