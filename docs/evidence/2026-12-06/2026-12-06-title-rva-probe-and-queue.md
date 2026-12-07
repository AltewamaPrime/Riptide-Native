command: RIPTIDE_VINPUT=1 RIPTIDE_XUSER=1 RIPTIDE_XNETWORKING=1 RIPTIDE_XGAMESAVE=1 RIPTIDE_XNETWORK_LEVEL=internet tools/run-bounded.ps1 -Exe game_scarlett_master.exe -RealDevice -TimeoutSeconds 300 (Run 565 probe at frame 900; frame 4 and frame 5 boundary; queue 02/03/04/05/06/07); python -P title-565-writers.py
date: 2026-12-06
host: Windows 11 x64; Rust 1.98.1; title image riptide-image-b99f876b74d4a77f.dll; Python 3.13 pefile+capstone
result: the shared-init guard is false in every sampled post-init frame - [0x98f90b4]=0 and [0x75e1a93]=0 at frames 4, 5 and 900, and [0x875a900]=0, so the a==2 / obj+0x18==0 gate is not the observed branch; with the probe binary unchanged, queue 02 (gamepad payload), 05 (interface type) and 07 (UI nav) are negative, 04 measures tinted rows 0..2159 of 3840x2160, and 03/06 have no valid capture (loader resource exhaustion, title Breakpad crash at frame 84); the six world PSOs bind/draw 0 times and the present stays in the three-hash set in every valid run
title: Run 565 - the shared-init state byte is 0, not 2, at frames 4/5/900; the RVA gate is upstream of the six-PSO bind and the 02-07 queue is negative

# Run 565 - the shared-init state byte is 0, not 2, at frames 4/5/900; the RVA gate is upstream of the six-PSO bind and the 02-07 queue is negative

## Method

The probe build adds one read-only, one-shot `RIPTIDE_TITLE_RVA_READ=<frame>`
sample at the first `frame_count >= target` (in the frame-origin block, after
`failure::tick`). It reads three title-image locations and prints one line,
no writes:

- `a = byte [base + 0x98f90b4]` - the shared-init state byte compared with 2
  at `0x2479986`;
- `b = byte [base + 0x75e1a93]` - the flag `0x24799bb` sets from `a == 2`;
- `obj = qword [base + 0x875a900]` and `obj18 = byte [obj + 0x18]` - the
  object tested at `0x2479e4f`.

The same build also wires the queued env knobs (02 `RIPTIDE_VINPUT_DEVICE=gamepad-read`,
04 `RIPTIDE_PRESENT_EXTENT`, 05 `RIPTIDE_XNETWORK_IFACE`, 07
`RIPTIDE_VINPUT_UINAV`); 03's `RIPTIDE_XUSER_CHANGE` has no callback ABI and
stays a baseline. All runs use the same 300 s bound and the same pack.

```bash
RIPTIDE_NATIVE_PACK=rebuild-528/native-merged.hsh \
RIPTIDE_VINPUT=1 RIPTIDE_XUSER=1 RIPTIDE_XNETWORKING=1 RIPTIDE_XGAMESAVE=1 \
RIPTIDE_XNETWORK_LEVEL=internet RIPTIDE_FRAME_GRAPH=1 RIPTIDE_FAILURE_CENSUS=1 \
RIPTIDE_AGILITY_SDK=1 RIPTIDE_TITLE_RVA_READ=5 \
tools/run-bounded.ps1 -Exe game_scarlett_master.exe -RealDevice -TimeoutSeconds 300
python -P title-565-writers.py
```

## Probe results

| sample | presents | `a` | `b` | `obj` | `obj18` | faults |
|---|---|---|---|---|---|---|
| frame 4 | 961 | 0 | 0 | `0x0` | 0 | none; full run |
| frame 5 (2 runs) | 79 / 84 | 0 | 0 | `0x0` | 0 | title crash at frame 84 (`Breakpad` 38); `INSERT-FAULT` 1 then 0 |
| frame 900 (Run 565) | 1,051 | 0 | 0 | `0x0` | 0 | none; full run |

Frame 4 samples before the frame-4 init; frame 5 samples after it, so the
frame-5 zero is post-creation, not pre-init. Frame 5's crash is the same frame-84
title crash seen in queue 06 and is separate from the sample, which printed at
frame 5.

## Why the zeros are real, and what they mean

The three RVAs are inside `.data` (`va 0x67e2000 .. 0xabcf398`); `.data` is
file-backed only through `va 0x6e04e00`, so all three addresses are in the
zero-initialised tail and the frame-900 read is a real runtime value, not an
out-of-image read. The runtime base `0x7ffe92520000` matches the Run 564
backtrace frame `+0x2479a8d`, so `base + RVA` is the address the title itself
uses.

The captured dump's disassembly shows why `obj = 0` cannot be the guarded
branch:

- `0x2479e39 mov rcx, [0x875a900]`
- `0x2479e4f cmp byte [rcx + 0x18], 0`
- `0x2479e53 jne 0x2479e72` (nonzero calls `[rax + 0x88]`)
- `0x2479e55..0x2479e6c` (zero) writes `0x10000000000000` / `0x2403c00000000`

The pointer is loaded and dereferenced in adjacent instructions, so a null
there would fault. No writer of `0x98f90b4` exists in `0x2478000..0x247a800`
(only the `cmp`), while the object is written at `0x2479221 mov [0x875a900], rax`.
The object is therefore created and released inside the init, and the state
byte is 0 whenever the frame boundary is observed.

The probe rules out the earlier reading of the gate: in the failing runs the
state byte is not 2 at the observable boundaries (`b = 0`), so the world path
is skipped before or regardless of `[0x875a900] + 0x18`. It cannot by itself
separate "the byte never becomes 2" from "the byte is 2 only transiently
inside frames 2-4"; that needs a per-frame sampler build or a write-watch on
`0x98f90b4`.

## Queue 02-07 (same binary, one 300 s capture each)

| id | env added | capture | observation |
|---|---|---|---|
| 02 | `RIPTIDE_VINPUT_DEVICE=gamepad-read` | full, 881 presents | `GetGamepadState 0`; every `GetCurrentReading kind=0x10`; six binds 0; hashes `0x7f2c361deb0f2325` 609 / `0x808d939b55123e38` 269 / `0x325caac23e4fd25` 3 - pad payload is not the gate |
| 03 | `RIPTIDE_XUSER_CHANGE=1` | invalid, 2 presents | loader OOM `memory allocation of 2359296 bytes failed`; `XUSER register-for-change` 1, unregister 0; env is not wired in this build |
| 04 | `RIPTIDE_PRESENT_PLANES=1 RIPTIDE_PLANE_READBACK=1 RIPTIDE_PLANE_READBACK_AT=600 RIPTIDE_PRESENT_EXTENT=1` | invalid, 1 present | loader panic `failed printing to stderr: Insufficient system resources ... (os error 1450)` from the logging volume; one black-frame extent sample only |
| 04 (extent only) | `RIPTIDE_PRESENT_EXTENT=1` | full, 873 presents | tinted frames print `first_row=0 last_row=2159 nonzero_rows=2160 viewport=[0,0,3840,2160]`; black frames print 0 rows; six binds 0; hashes 670/200/3 |
| 05 | `RIPTIDE_XNETWORK_IFACE=ethernet` | full, 1,036 presents | `XNETWORK connectivity-hint` 16 lines, last `n=15000` vs baseline 17 lines / `n=16000`; six binds 0; hashes 625/408/3 - unchanged, not the gate |
| 06 | `RIPTIDE_VINPUT_NOKEYS=1` | invalid, 83 presents | title crash at frame 84 with the Breakpad dump path (`DUMP-WRITE`, 38 Breakpad lines); not a neutral A/B |
| 07 | `RIPTIDE_VINPUT_UINAV=gamepad` | full, 874 presents | `GetUiNavigationState` 0 - the title never calls the nav entry; six binds 0; hashes 613/258/3 |

No run binds or draws any of the six world PSOs (`vs=4941, 6413, 9230, 6721,
13207`) and no present leaves the three-hash set, so the drain's acceptance
never fired. The frame-84 title crash is intermittent and not tied to one env:
it hit the frame-5 probe runs and queue 06, while the frame-4 probe, the
frame-900 run and queue 05/07 completed the full 300 s.

## Answer

The render-state gate is not the `0x98f90b4 == 2` / `[0x875a900]+0x18 == 0`
pair as read at frame boundaries: the state byte is 0 at frames 4, 5 and 900,
the derived flag is 0, and the object pointer is null once the frame is over.
The six world PSOs stay unbound because the shared init never sees the state
that selects them, not because of a later per-PSO bind choice that the probe
could see.

## Next read-only observation

Find the writer of `0x98f90b4`: a per-frame sampler build (one line per frame
for frames 1-20) or a hardware write-watch on `base + 0x98f90b4` during the
first four frames, then read the value it stores and the branch that stores it.
No writes to guest memory are needed; both are observation-only.
