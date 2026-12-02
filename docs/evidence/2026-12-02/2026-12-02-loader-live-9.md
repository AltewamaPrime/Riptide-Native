# Live loader run 9: full path recovered — `appdata0.rpf` under `D:\LocalDumps`

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-9`
- Runner: `sha256=39D8105E769299A90416BF622B962A244D965489256A62A8FC54F48FEFFF0C77`

## First failure

Same site, same zeroed output:

```text
BREAKPOINT rip=0x7ff8cbdd7178 game_scarlett_master.exe+0x2237178
BREAKPOINT rsi=0xd01539b00 owner=private/heap
BREAKPOINT rsi+0xc=0x0 ZERO
```

The VEH then recovered the path from the key buffers:

```text
BREAKPOINT path key buffer: appdata0.rpf
BREAKPOINT path key buffer: ppdata0.rpf
... (suffixes of the same string)
BREAKPOINT path key literal: D:\LocalDumps
BREAKPOINT path key literal: D:/LocalDumps
```

The key is **`appdata0.rpf`**; the root literal is **`D:\LocalDumps`**. The title is
looking for its appdata package under that default root, not under the mounted package.
The title folder has `appdata0.rpf` (8,880 bytes) at its top level, and `G:` maps to that
folder, but the lookup never asks for `G:\appdata0.rpf`.

## Second rejected hypothesis: G:/T: mounts populate the cache

Run 8 mounted G: and T: successfully; run 9 confirms the failing lookup is unchanged
(same site, same empty output) and is a search for `appdata0.rpf` under
`D:\LocalDumps`. The per-process DOS-device mounts do **not** populate the title's
internal path cache. They changed boot activity (`OpenFile`, sixth QAPI pair) but not
this cache.

## New activity

```text
MISSING-DSTORAGE OpenFile from game_scarlett_master.exe+0x28c8c21 -> failure
MISSING-QAPI b884675d-b738-4a9c-815d-9a9a1e0c6c9b / b884675d-… from +0x55de08c
```

`OpenFile` was called and tolerated; per ADR 0010 storage is now its own
DirectStorage/BCPack milestone, deferred and not faked. The sixth QAPI pair appeared and
was tolerated.

### QAPI pairs, first-seen order

| # | provider | iid |
|---:|---|---|
| 1 | `073b7dcb-1fcf-4030-94be-e3c9eb623428` | same |
| 2 | `37e56907-2f10-41e8-b72f-36edb185331a` | `bf2346b2-39af-4658-b5ea-44713c7e83b3` |
| 3 | `01acd177-91f9-4763-a38e-ccbb55ce32e0` | same |
| 4 | `973a344e-24bf-4d0f-8457-56c534892b29` | `2549f142-6419-4a06-97b5-931aab7c2f34` |
| 5 | `e349bd1a-fc20-4e40-b99c-4178cc6b409f` | `1861cf2e-e18b-4834-a9f5-b4a4e6efb4cf` |
| 6 | `b884675d-b738-4a9c-815d-9a9a1e0c6c9b` | same |

## Parsed and bound

```text
runner sha256=39D8105E769299A90416BF622B962A244D965489256A62A8FC54F48FEFFF0C77
mode: entry
parsed: base=0x7ff8c9ba0000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=23 host=470 title=72 missing=22
traps bound: 22
```

## What this means

- The failing surface is a **data/package lookup**: `appdata0.rpf` under
  `D:\LocalDumps`.
- The title's internal path root is not the mounted `G:`; the mount layer is not the
  producer of that root.
- The next question is the producer of `D:\LocalDumps`: the platform layer/area that
  registers a root, or a configuration read that supplies it. Path API logging and the
  mount-table producer are the next cheap steps.
- No `D:\LocalDumps` directory was created and `+0xc` was not written.

## Source checks for `D:\LocalDumps`

- The title imports only `GetModuleFileNameA/W` from path-root APIs; it does **not**
  import `GetCurrentDirectory`, `GetTempPath`, `SHGetKnownFolderPath`,
  `XPersistentLocalStorage*` or similar. No HLE path getter returns `D:\LocalDumps`.
- `MicrosoftGame.Config` has `<PersistentLocalStorage><SizeMB>2048</SizeMB>` but no
  path. `appdata0.rpf`, `microsoft_gameconfig.bin` and the layout XML contain no
  `LocalDumps` string.
- The literal is in the title at `0x678d1bb`, next to `upload_file_minidump` and
  `ForceUseLocalServices` — crash/telemetry strings. `appdata0.rpf` is not a literal;
  the key buffer is filled at runtime.
- The title imports `CreateFileW`, `GetFileAttributesW`, `GetFileAttributesExW`,
  `FindFirstFileW`, `CreateDirectoryW`, `DeleteFileW` and `MoveFileExW`; logging
  wrappers now forward them and record the first path per API with the caller.

## Launch integrity

The run was launched through `tools/run-bounded.ps1` with the runner hash recorded above;
the lock was created new and released in `finally`. No directory was created.
