# Live runs

This guide is for contributors who have their own copy of the title and want to
take a `needs-live` or `evidence` issue. It covers the bounded launcher, the
environment gates that answer a specific question, and the counters to record.
The evidence and claim rules are in
[CONTRIBUTING](../CONTRIBUTING.md#evidence-discipline); the launcher is
`tools/run-bounded.ps1`.

## Before you start

### Build

The launcher always rebuilds its target, the release `run` example:

```powershell
cargo build --release -p riptide-loader --example run
```

Install the prerequisites in [Build](../CONTRIBUTING.md#build) first: Windows
10/11 x64, Rust 1.98.1, a D3D12 capable GPU and the Windows SDK. The launcher
rebuilds on every run, so a previous build does not excuse a broken toolchain.

### Title

`-Exe` is the path to the title executable, for example
`...\game_scarlett_master.exe`. Record the title build (the version folder or
the file version) with the run: a different game build is a different
measurement. The folder that contains the executable is mounted as `G:` for
the run, so keep the title's data beside it.

### Cache

`-Cache` is a writable directory outside the checkout. The launcher refuses a
path inside the repository (`CACHE INSIDE REPO`, exit 8), deletes an existing
directory at that path, and recreates it. Point it at a new per-run directory
such as `C:\Users\<you>\AppData\Local\Temp\riptide-live-1`; never point it at
data you want to keep. The parent directory must already exist.

### Shader pack

Set `RIPTIDE_NATIVE_PACK` to the `.hsh` pack that matches the runner and the
title build:

```powershell
$env:RIPTIDE_NATIVE_PACK = 'C:\packs\riptide-native-release.hsh'
```

The file must exist. The pack is built from the title's shaders and pipelines
and is never committed to this repository. The pack must live outside the
repository: a relative path resolves against the repository root, and both
bounded runners refuse an in-tree path before taking the lock. Use the pack for
the same profile as the runner: the launcher builds release, so use a release
pack.

A real-device run without a pack creates zero graphics PSOs and makes zero
draws, while presents and dispatches still look healthy. The launcher now
refuses that mistake before taking the lock (`RIPTIDE_NATIVE_PACK MISSING`,
exit 9), but a direct runner invocation or an older launcher does not.

### Pack coverage

`native_pack_coverage` audits a shader dump against the pack the runner will
load, without starting the title. From the repository root, for a release pack:

```powershell
# The expected value is the first 16 bytes of the fingerprint the pack was built with.
cargo run --release -q -p riptide-render --bin native_pack_coverage -- `
  --dump 'C:\path\to\shader-dump' 'C:\packs\riptide-native-release.hsh' `
  --expect-fingerprint '<hex>'
```

The tool prints `fingerprint=<hex>` in the header, directly after the
node-mask line. The tool also prints `pack-fingerprint=<hex>`, the first
16 bytes of the build fingerprint the pack was keyed with, from
`<pack>.fingerprint`, or `pack-fingerprint=absent` for a pack without one
(the audit still runs); a sidecar mismatch prints
`pack-fingerprint-mismatch sidecar=... current=...` and exits `2` before any
container is audited. `--expect-fingerprint` takes the first 16 bytes of the
fingerprint of the build that wrote the pack; the full fingerprint and the
16-byte form are both accepted, in upper or lower case. A mismatch prints
`fingerprint-mismatch expected=... current=...` and exits `2` before any
container is audited, so no `present` or `missing` row is produced. The flag
only refuses a run whose build does not match the expected fingerprint; it does
not repair the pack or change its keys.

The dump directory must live outside the repository;
`tools/run-bounded.ps1` and `tools/run-bounded-proton.sh` refuse an in-tree path,
resolve a relative path against the repository root and forward the absolute
path so the launch directory cannot change its meaning. The dump may be a directory of
`<blake3[:16]>.bin` containers, a directory of
legacy `<id>-stream.txt` pairs, or both. A legacy stream names its
`<id>-vertex.bin`, `<id>-pixel.bin`, `<id>-compute.bin` or `<id>-mesh.bin`
siblings for the stages it records with a nonzero byte count; a named sibling
the dump does not hold is a `missing-input`. `--dump` is optional: the first positional argument takes the
same directory, or one `<id>-stream.txt` or `<hash>.bin` file to audit a single
input. Only `.bin` files whose stem is 16 hex digits and `<id>-stream.txt` files
whose `<id>` is numeric are read; any other file is ignored, so an empty audit
means the path holds no audited inputs.

The exit status is the gate. `0` means at least one container was audited and
every audited container has a key in the pack. `1` means a key is missing, a
container has no known stage (`unknown-stage`), a stream declares a sibling
that is absent (`missing-input`), or nothing was audited. The last case prints
`empty-audit reason=no containers audited` before the totals: an empty
directory is not `0 missing`, it is a failed gate. A malformed command line, a
mismatched `--expect-fingerprint`, or a pack sidecar that is mismatched, empty,
malformed or unreadable exits `2`.

Leave `--node-mask` unset. Its default `0` is read per stage: compute (`Cs`)
keys use the pack writer's console node mask `1`, while graphics (`Vs`, `Ps`,
`Ms`) use `0`. The header prints `node mask=0 [compute 1]`, and a `<hash>.bin`
compute line ends `stage=CS key=... mask=1`. A nonzero `--node-mask` overrides
every stage, so it cannot repair one stage's miss without moving the others.
The key also contains the translator fingerprint of the build running the
audit, profile and features included; use the same build, profile and features
that wrote the pack. A dump audited from another build can report fingerprint
misses that are not missing shaders; `--expect-fingerprint` refuses that run
before the audit instead of reporting those misses.

For a report, paste the `fingerprint=` and `pack-fingerprint=` header lines
(or `pack-fingerprint=absent`), the `totals` line and every `per-stage` line,
then the pack size in bytes and the number of containers in the dump:

```text
fingerprint=<hex>
pack-fingerprint=<hex>
totals distinct=<n> present=<n> missing=<n> unknown-stage=<n> missing-input=<n>
per-stage stage=<VS|PS|CS|MS> distinct=<n> present=<n> missing=<n> first-missing=<key>,...
pack: <bytes> B
dump: <n> containers
```

A 0-miss audit only proves the dumped containers resolve: Run 528 (historical;
`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md` on
`research/483-pso-gap` at `dbc0f30`) still missed 1,229 compute keys that were
never dumped, so keep the dump and the audit together.

## Run one bounded instance

From a PowerShell prompt in the repository root:

```powershell
tools\run-bounded.ps1 `
  -Exe 'C:\path\to\game_scarlett_master.exe' `
  -Cache 'C:\path\to\cache\riptide-live-1' `
  -TimeoutSeconds 120 `
  -RealDevice
```

If script execution is restricted, use the same parameters through
`powershell -File tools\run-bounded.ps1 ...`. `-RealDevice` sets
`RIPTIDE_D3D12_REAL=1` for the runner and forwards `RIPTIDE_NATIVE_PACK`.

The launcher builds the release runner, hashes it, copies the runner and PDB
into the cache, takes the lock, starts the runner with `--exe`, `--cache` and
`--runner-hash`, waits for the timeout, kills the process when it expires,
releases the lock, and removes the dump and crash logs unless `-KeepDump`.

The run's logs are in the cache: `stdout.log`, `stderr.log`,
`loader-report.txt` and `runner-sha256.txt`. The launcher's console output is a
summary; the counters below are in `stderr.log`. A bounded run normally ends
with `timeout=true`. That is the wall doing its job, not a failure.

### The lock

`-LockPath` sets the measurement lock file. The default is
`<repo>\..\..\public-v082\tools\game.lock`; a relative path is resolved against
the repository root. The launcher creates the file new, so `LOCK HELD` means
another run owns it, and removes it in `finally`, including after a failed run.
The lock's directory must exist (`LOCK DIR MISSING`, exit 5). Pass the same
`-LockPath` to every run on the machine; otherwise two runs use different locks
and do not serialize. `-ValidateOnly` checks the executable, cache and lock and
takes and releases the lock without building or launching; with `-RealDevice`
it also checks the pack preconditions.

### 120 s or 300 s

`-TimeoutSeconds` is the wall, not a target runtime. The default is 120 s.

- 120 s for a counter check: presence, presents, draws, dispatches, and whether
  the run reaches the present path at all.
- 300 s when the question is whether the title reaches and holds the draw
  phase, or when you need steady-state counters. The mesh-PSO precompile can
  take about 90 s; a 120 s cut can end while the run is still in the
  transition, before the steady-state draw/dispatch loop is established.

A 300 s run costs the machine and the lock five minutes; use it when the
question needs it, not by default.

## Which gate answers which question

The gates are environment variables read by the loader. `tools/run-bounded.ps1`
passes its environment to the runner, so set one in the same PowerShell session
before you launch:

```powershell
$env:RIPTIDE_DRAW_TRACE = '1'
tools\run-bounded.ps1 -Exe 'C:\path\to\game_scarlett_master.exe' `
  -Cache 'C:\path\to\cache\riptide-live-1' -TimeoutSeconds 120 -RealDevice
```

Set one gate at a time unless you are deliberately comparing them; each gate
adds lines to `stderr.log` and some are large. Remove the variable after the
run.

Seven of the gates below — `RIPTIDE_DRAW_TRACE`, `RIPTIDE_FRAME_PROBE`, `RIPTIDE_MESH_BIND`, `RIPTIDE_UI_STATE`, `RIPTIDE_QAPI_TRACE`, `RIPTIDE_DESC_WINDOW` and `RIPTIDE_PRESENT_DUMP` — exist only on `research/483-pso-gap`. On `master` the loader is the older HLE (`d3d12_xs.rs` is about 15k lines there, about 25k on the branch), so setting them does nothing and produces no log lines. `RIPTIDE_D3D12_REAL`, `RIPTIDE_NATIVE_PACK`, `RIPTIDE_SHADER_DUMP`, `RIPTIDE_FENCE_ORACLE` and `RIPTIDE_SKIP_CLEARS` exist on both.

| Gate | What it logs | Question it answers |
| --- | --- | --- |
| `RIPTIDE_DRAW_TRACE` | `DRAW-TRACE` lines for the first 40 draws: PSO and container, target, viewport and scissor, blend/depth/cull, root constants, SRV lists | What does the draw chain issue, and with which pipeline and target state? |
| `RIPTIDE_FRAME_PROBE=<present>` | One present's draw chain, clear order and 8x8 readback grid (`FRAME-PROBE`) when the given present index is reached | Why is this frame black? What happens inside one frame? |
| `RIPTIDE_MESH_BIND` | The first 8 `SetPipelineState` calls that bind an `Ms` pipeline (`MESH-BIND n=`) | Did the title bind a mesh pipeline at all? No line means no bind. |
| `RIPTIDE_UI_STATE` | The first depth-less (UI) draw's state: target, blend, write mask, PS length and hash, input layout, roots, constants, descriptors (`UI-STATE`) | Is the UI pass configured as the pixels suggest, and does it run? |
| `RIPTIDE_PRESENT_DUMP=<path>` | Writes the presented image to the path (first frame and the first RGB frames, up to 6) and logs `D3D12-PRESENT dump` | What is actually presented? The file is a capture: keep it outside the repository and never commit it. |
| `RIPTIDE_QAPI_TRACE` | Every `QueryApiImpl` call in order (`QAPI n= provider= iid=`), including repeats | Which QAPI interface is the title polling or waiting on? The trace can be large; record counts and excerpts. |
| `RIPTIDE_DESC_WINDOW` | On by default; `=0` disables the reserved descriptor-table window and the `DESC-TABLE-WINDOW` lines | Is the descriptor-window path changing the draw or present result? A/B the same binary. |

The draw and present gates live in
`crates/riptide-loader/src/hle/d3d12_xs.rs`; the QAPI gate lives in
`crates/riptide-loader/src/hle/xgameruntime.rs`.

`stage=` is not one of the draw gates. Set `RIPTIDE_FENCE_ORACLE=1` to log
`FENCE-ORACLE stage=<stage> completed=<value> removed=<bool> first=<bool>` at
the host stages (Device/Queue, RootSignature, PSOs, CBV, Queue,
ResourcesHeaps). The last line names the last stage that completed;
`removed=true` marks device loss at that stage.

Set `RIPTIDE_DEVICE_REMOVED_PROBE=1` to log `DEVICE-REMOVED` and
`DEVICE-REMOVED-TRANSITION` with the reason. Record `absent` for device removal
only when `RIPTIDE_DEVICE_REMOVED_PROBE` or `RIPTIDE_FENCE_ORACLE` was on;
without one of them, the lines cannot appear.

## Log prefixes

A run report quotes a raw log line, so this table maps the prefixes that exist
on `master` to the code that emits them. The examples are excerpts from the
evidence under `docs/evidence/`; `...` elides a field for width, and `<key>` is
a redaction the evidence itself uses.

| prefix | what it reports | first file:line | one real example |
| --- | --- | --- | --- |
| `NATIVE-PACK` | Loader pack load and parse, including the fingerprint-sidecar check and its refusal | `crates/riptide-loader/src/hle/native_pack.rs:85` | `NATIVE-PACK loaded 2915 bytes from ...\riptide-native-53-release.hsh` |
| `NATIVE-BIND` | Console wrapper, root and descriptor-table binding, and refusals that return `E_NOTIMPL` | `crates/riptide-loader/src/hle/d3d12_xs.rs:16292` | `NATIVE-BIND heap host_gpu_start=0x5678a01000000` |
| `D3D12-STREAM` | Per-interval and per-frame list, draw, dispatch and copy counters, with skipped views and draws | `crates/riptide-loader/src/hle/d3d12_xs.rs:12867` | `D3D12-STREAM after close: lists=581 ... calls=591 draws=0 dispatches=0 copies=0` |
| `D3D12-PRESENT` | Swapchain copy and present, with the image readback fields | `crates/riptide-loader/src/hle/d3d12_xs.rs:10299` | `D3D12-PRESENT image width=3840 height=2160 bytes=33177600 nonzero=0 equal=true psnr_db=inf hash=0x7f2c361deb0f2325 plane_hash=0x7f2c361deb0f2325` |
| `D3D12-PSO` | Graphics and compute pipeline creation, including failures | `crates/riptide-loader/src/hle/d3d12_xs.rs:4095` | `D3D12-PSO graphics object=0x299fbbe5ef0 root=0x2995cb1ab70 stage=Vs first=3532 ps=3829 rtv=87 dsv=0 targets=1 topology=Triangle` |
| `D3D12-LIST` | Command-list calls, first-call names, and clear and barrier lines | `crates/riptide-loader/src/hle/d3d12_xs.rs:12443` | `D3D12-LIST first-list call 1 Unknown from game_scarlett_master.exe+0x2478ba4` |
| `D3D12-VIEW` | View creation on a descriptor heap, including skips and rejections | `crates/riptide-loader/src/hle/d3d12_xs.rs:4769` | `D3D12-VIEW Device.CreateShaderResourceView n=1 ... handle=0x1ec20000 d0=0x2a d1=0x2 d2=0x1688` |
| `D3D12-RESOURCE` | Resource creation, refusals and the backing map | `crates/riptide-loader/src/hle/d3d12_xs.rs:1639` | `D3D12-RESOURCE CreateCommittedResource3 heap_flags=0x8 layout=0x3 castable=0 dim=3 width=3840 height=2160 format=28 flags=0x300005 ... hr=0x0` |
| `SHADER-PREPARE` | Shader translation refusal, with the reason and the container that could not be translated | `crates/riptide-loader/src/hle/d3d12_xs.rs:4635` | `SHADER-PREPARE native console shader: native container <key> is not in the translation pack: pipeline <key> (Cs) is not in the pack ... caller=<key> -> E_FAIL` |

`D3D12-DESC` placement lines and the `FRAME-PROBE` frame probes exist only on
`research/483-pso-gap`; they are out of scope for this table until that branch
merges, so every row above is true for `master`.

## What to record

Record the run header and the fields below. The header needs the exact command,
the wall (`-TimeoutSeconds` and the launcher's `timeout=` line), the title
build and the host. Counts, hashes and short log excerpts are evidence; title
memory, dumps and captures are not.

```text
host: Windows 11, <GPU>
command: tools\run-bounded.ps1 -Exe <path> -Cache <dir> -TimeoutSeconds 120 -RealDevice
wall: 120 s, timeout=true
title: <version folder or file version>
date: 2026-12-06
```

| Field | Where it comes from | Record |
| --- | --- | --- |
| Command and wall | the launcher invocation and its `timeout=` line | The exact command, the timeout value, and `timeout=true/false`. |
| Presents | the last `D3D12-PRESENT accepted presents=N` line, or the last `D3D12-PRESENT presents=N failed hr=` line | `N`. |
| `D3D12-STREAM` | the last `D3D12-STREAM after submit:` line | These seven required counters, each `N`: `lists=`, `frames=`, `draws=`, `dispatches=`, `copies=`, `skipped_views=` and `skipped_draws=`. |
| Present hash and nonzero | the last `D3D12-PRESENT image` line: `nonzero=N`, `hash=0x...` and `plane_hash=0x...` | The count and both hashes; if there is no image line, say so and quote the named copy failure. |
| `stage=` | the last `FENCE-ORACLE stage=...` line with `RIPTIDE_FENCE_ORACLE=1` | The stage, `completed=`, and `removed=`. |
| `Game State` | the title's crash log under `<cache>\temp\*.crash.log`; run with `-KeepDump` so the launcher does not delete it | The `Game State:` and `Frame:` lines; record `absent` only when a run with `-KeepDump` produced no crash log. |
| `MESH-BIND` | the `MESH-BIND n=` lines with `RIPTIDE_MESH_BIND=1` | The highest `n` logged (at least that many binds), or `0` when the gate logged no bind. |
| Device removal | any `DEVICE-REMOVED` or `DEVICE-REMOVED-TRANSITION` line, or `removed=true` in a `FENCE-ORACLE` line | The first line, with its `reason=` when present, or `absent`. |

Never paste title memory, a minidump, a crash log body or a frame capture. Keep
the address and the count, not the bytes. A `RIPTIDE_PRESENT_DUMP` file and a
`-KeepDump` minidump stay outside the repository and are not attached to an
issue or a pull request.

## Rules

- One instance per machine. Do not start a second bounded run while one is
  running, even with a different cache or lock; the GPU, the title and the
  counters are shared.
- Take the lock and release it. Use the launcher: it creates the lock new and
  releases it in `finally`. If it prints `LOCK HELD`, wait for the owner. Do not
  delete a lock you do not own.
- Never commit dumps or captures. `*.dmp`, `*.crash.log`,
  `RIPTIDE_PRESENT_DUMP` output, frame captures and screenshots with title
  content stay out of the tree. `tools/payload-guard.py` enforces the
  extensions and the 5 MB cap in CI.
- Evidence is counts, hashes and log excerpts. Record the command, wall, title
  build and date with them. Keep the address and the count, never the bytes.
- Use a new cache outside the checkout for each run; the launcher deletes the
  cache it is given.
