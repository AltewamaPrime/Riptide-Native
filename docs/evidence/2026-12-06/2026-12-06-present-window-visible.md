command: RIPTIDE_PRESENT_WINDOW=1 RIPTIDE_VINPUT=1 RIPTIDE_XUSER=1 RIPTIDE_XNETWORKING=1 RIPTIDE_XGAMESAVE=1 RIPTIDE_XNETWORK_LEVEL=internet tools/run-bounded.ps1 -Exe game_scarlett_master.exe -RealDevice -TimeoutSeconds 300; EnumWindows/CopyFromScreen capture at 0..280 s; RIPTIDE_MOVIE_LOOP=60 on the same binary before the window change
date: 2026-12-06
host: Windows 11 x64; Rust 1.98.1; title image riptide-image-b99f876b74d4a77f.dll; Python 3.13 pefile+capstone
result: with RIPTIDE_PRESENT_WINDOW=1 the present window is visible for the whole 300 s run (client 1920x1061, hwnd 0x1bd09b2, 1,241 presents) and shows the title's own black -> transition -> tint cycle (349 unique colours at t=180 s), while the knob-off 180 s control stays hidden with no PRESENT-WINDOW line and the same three hashes; the movie loop probe resolves g6863518 but its vtable is base+0x659e650, not the two movie-job vtables, so no job validated and no write happened
title: Present window shows the title's frames; the movie job does not validate at frame 60

# Present window shows the title's frames; the movie job does not validate at frame 60

## Method

The present window was created hidden and 256x256 at the first present. With
`RIPTIDE_PRESENT_WINDOW` set, the same code now:

- sizes the window so the client area fits the swapchain aspect within
  1920x1080 (`present_window_client`, 3840x2160 -> 1920x1080 requested);
- calls `AdjustWindowRect`, `SetWindowPos`, `ShowWindow(SW_SHOW)` and
  `SetForegroundWindow` after the swapchain is created;
- pumps up to 64 messages per present on the presenting thread;
- logs `PRESENT-WINDOW shown hwnd=... client=... requested=... swap=...` once,
  with the client measured by `GetClientRect`.

With the variable absent, every new call returns before any Windows API call.
The swapchain size/format (3840x2160, format 28), the copy and the present
interval are untouched.

```bash
RIPTIDE_NATIVE_PACK=rebuild-528/native-merged.hsh \
RIPTIDE_VINPUT=1 RIPTIDE_XUSER=1 RIPTIDE_XNETWORKING=1 RIPTIDE_XGAMESAVE=1 \
RIPTIDE_XNETWORK_LEVEL=internet RIPTIDE_AGILITY_SDK=1 RIPTIDE_PRESENT_WINDOW=1 \
tools/run-bounded.ps1 -Exe game_scarlett_master.exe -RealDevice -TimeoutSeconds 300
```

The capture script enumerates visible top-level windows titled `Riptide
present`, brings the window forward, copies its client area from the screen and
samples every 16th pixel for the colour count and mean.

## Visible window (300 s, knob on)

`PRESENT-WINDOW shown hwnd=0x1bd09b2 client=1920x1061 requested=1920x1080
swap=3840x2160`. The measured client is 19 px shorter than requested because
`AdjustWindowRect` does not include the DWM extended frame.

The run took 322 s wall, 1,241 presents, no `INSERT-FAULT`, Breakpad,
`0xc0000374`, `CPP-THROW`, allocation failure or `os error 1450`. Present
hashes were `0x7f2c361deb0f2325` 714 / `0x808d939b55123e38` 524 /
`0x325caac23e4fd25` 3, and the six world PSOs bound 0 times.

| elapsed | `IsWindowVisible` | client | unique colours | mean RGB |
|---|---|---|---|---|
| 0 s | true | 1920x1061 | 34 | 2,2,2 |
| 100 s | true | 1920x1061 | 38 | 2,2,2 |
| 120 s | true | 1920x1061 | 38 | 2,2,2 |
| 140 s | true | 1920x1061 | 38 | 2,2,2 |
| 160 s | true | 1920x1061 | 59 | 16,16,22 |
| 180 s | true | 1920x1061 | 349 | 25,22,21 |
| 200 s | true | 1920x1061 | 289 | 25,22,21 |
| 220 s | true | 1920x1061 | 242 | 25,22,20 |
| 240 s | true | 1920x1061 | 62 | 16,16,22 |
| 260 s | true | 1920x1061 | 39 | 2,2,2 |
| 280 s | true | 1920x1061 | 62 | 16,16,22 |

The window is visible at every sample and shows the same cycle as the present
hashes: near-black frames, a transition, and the tint frame with hundreds of
distinct colours. This is the title's own presented image, not a white window
and not the readback.

## Default-off control (180 s, knob absent)

532 presents, `PRESENT-WINDOW` lines 0, hashes `0x7f2c361deb0f2325` 505 /
`0x808d939b55123e38` 24 / `0x325caac23e4fd25` 3, six binds 0, no faults. A
separate enumerator found the window titled `Riptide present` at 10 of 10
samples and `IsWindowVisible` was false at every one. A 60 s attempt reached
only frame 1 (the title's boot/PSO phase), which is why the control is 180 s.

## Movie job (same binary, before the window change)

`RIPTIDE_MOVIE_LOOP=60` produced one line and no clear:

```
MOVIE-LOOP-NOJOB frame=60 g6863518=0xd01579400 g68634e0=0xd01579480
vtable=0x7ffe98abe650 manager=0x7ffe99a02c10 count=0 table=0x0 player=0x0
```

`0x7ffe98abe650` is base+`0x659e650`, not base+`0x61bd3c0` or base+`0x61b42b0`,
so neither global holds a movie job of the expected class; the manager table
reports count 0. No `MOVIE-LOOP` or `MOVIE-LOOP-CLEAR` line followed, no write
was made, and the run stayed at the same three hashes (1,039 presents, six
binds 0, no faults). Per the stop rule this line ends here.

The stated movie chain was checked byte-for-byte against the captured image
with a direct file-offset reader: `0x2348cc2 mov word [rsi+0x78],0x101`,
`0x2349096 cmp byte [rsi+0x78],0`, `0x3a1b6d1 mov byte [rax+0x1c9],bl` and
`0x442f39e mov al,[rsi+0x1c9]` / `0x442f3ac mov byte [rsi+0x1e5],al`.

## Answer

The present window is now visibly showing the title's own frames with the knob
on, and default behaviour is unchanged with it off. The movie-loop probe found
no valid movie job at frame 60, so the loop-flag hypothesis was not exercised
and no write was performed.
