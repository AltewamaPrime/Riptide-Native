# 0011: Fixed G: and T: mounts via per-process DOS devices

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0008 (dynamic dependencies), ADR 0010 (storage)

## Context

The title expects its package at `G:\...` and temporary files at `T:\...`. The
translator (`victory-hle/src/modules/files.rs:66-83, 855-856`) gives those letters fixed
mounts: `G:` is the package root, a second `g:` is a directory root, and `T:` is the
temp root. It hides a host drive of the same letter by rewriting paths in its file HLE.

Our loader currently binds file APIs straight to Windows. The title's own path resolver
(`+0x2237178`) is a virtual mount/path cache that starts empty; run 7 showed it asking
for `D:\LocalDumps`. The known-good configuration is the translator's fixed mounts, so
they come before more reverse engineering of the cache.

## Decision

### 1. Mount G: and T: for the process, before entry

`src/mounts.rs` maps `G:` to the title's folder (the package root) and `T:` to
`<cache>/temp` (created) using `DefineDosDeviceW` with `DDD_RAW_TARGET_PATH`. This is
the host mechanism behind `subst`: the mapping is per-process and shadows a host drive
of the same letter.

The mapping is verified by opening `<letter>:\` with `GetFileAttributesW`. A failed
mapping or unreadable root is a **hard error**; the loader does not silently run with
the wrong folder.

### 2. No path rewriting in this step

The title's resolver sees real `G:`/`T:` drives. If a host drive occupies the letter
and `DefineDosDeviceW` refuses the mapping, the fallback is the translator's file-HLE
path rewrite (`files.rs:147-184`), which is a larger, separate change. It is not
silently substituted.

### 3. D: is not mounted

`D:\LocalDumps` is a crash-dump fallback, not the package path. It is not created and
not redirected. If the expected `G:`/`T:` roots make the resolver stop asking for it,
that is the answer; if the assert stays or moves, the path cache/ producer question is
still open.

## Consequences

- Every entry run logs `virtual drive mounted G: -> <title folder>` and
  `T: -> <cache>/temp`.
- A host `G:` or `T:` drive is shadowed for this process only, and restored when the
  process exits.
- If the mapping fails, boot stops with the error instead of reading a host drive.

## Outcome of run 8 (2026-12-02)

Both mounts succeeded and entry ran. The `+0x2237178` assert stayed at the same site
with the same zeroed output; the mounts did **not** stop the failing path lookup. They
did change activity: `DStorage OpenFile` was called for the first time
(`+0x28c8c21`) and a sixth QAPI pair appeared. The full path was not recovered in that
run, so whether the path itself changed is still open; the VEH now scans stack,
registers and key buffers for it. No `D:\LocalDumps` directory was created. Evidence:
`docs/evidence/2026-12-02/2026-12-02-loader-live-8.md`.

## Second rejected hypothesis: mounts do not populate the title cache

Run 9 recovered the full keys: **`appdata0.rpf`** under the literal **`D:\LocalDumps`**.
G:/T: were mounted and verified, yet the lookup still asks for the appdata package under
`D:\LocalDumps`, not `G:\appdata0.rpf`, and the assert does not move. The per-process DOS
devices do not populate the title's internal path cache. The roots come from the
platform layer/config, not from the host drive mapping. Evidence:
`docs/evidence/2026-12-02/2026-12-02-loader-live-9.md`.

## Cleanup fix (2026-12-02)

Run 8 left `G:` and `T:` mapped after the process exited. The cause was the removal
flag: `DDD_REMOVE_DEFINITION` alone fails on a mapping made with
`DDD_RAW_TARGET_PATH` (ERROR_INVALID_NAME). `unmount_at` now uses
`DDD_REMOVE_DEFINITION | DDD_RAW_TARGET_PATH`; `mount_fixed` returns a `Mounts` guard
that unmounts on normal return; and `tools/run-bounded.ps1` removes both letters in its
`finally`, because a title that calls `ExitProcess` bypasses the guard. The leftover
mappings were removed and `subst` is empty after the test run.

## Run 10: the root is correct; the crash path is not the game path

Run 10 (`docs/evidence/2026-12-02/2026-12-02-loader-live-10.md`) logged
`GetFileAttributesW("G:\\appdata0.rpf")` succeeding and then `DStorage OpenFile` failing.
`G:` is the right root; the mount layer worked. `D:\LocalDumps` is the crash-reporting
fallback: after the assert the title writes a minidump to `T:\...dmp`, and the
`D:\LocalDumps` literal sits with `upload_file_minidump` / `ForceUseLocalServices` in
`.rdata`. It is not written by the loader and not a game-data root. No directory was
created.

## Third rejected hypothesis: the root was never wrong

After QAPI areas and mounts, the third candidate was a bad path root. It is rejected:
`G:\appdata0.rpf` exists and `GetFileAttributesW` succeeds; the failure is the next call,
`DStorage OpenFile`. `D:\LocalDumps` is the title's crash-reporting fallback, proven by
the `T:\...dmp` write after the assert. There is nothing to fix in the mount or root
layer; the storage file/queue path is the real work.

## Evidence

- `crates/riptide-loader/src/mounts.rs`; unit test maps a free letter, probes it and
  unmaps.
- Reference: `victory-hle/src/modules/files.rs:66-83` (`mount_at`), `:855-856` (fixed
  letters), `:147-184` (`translate`).
- `docs/evidence/2026-12-02/2026-12-02-loader-live-7.md` (path resolver and
  `D:\LocalDumps`).
