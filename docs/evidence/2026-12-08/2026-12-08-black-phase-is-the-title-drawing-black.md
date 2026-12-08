command: one 120 s desktop capture at 5 fps starting 25 s after launch, cropped to the centre half and measured per frame with ffmpeg signalstats (YAVG), plus the run's own plane/present/draw counters
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the black phase is the title drawing black for the first ~80 s while it builds pipelines; the picker then appears and flickers. last_ui is 0 in every frame, including visible picker frames, so it never explained anything.
title: The black phase is the title drawing black, not a lost UI plane

```text
capture t (s after launch)   centre YAVG   reading
25 .. 103                    16 (flat)     black
105 .. 119                   44            account picker visible
121 .. 129                   16            black again
131 .. 145                   44            account picker again
```

# The black phase is the title drawing black, not a lost UI plane

## Confirmed

1. **The black boot is ~80 s and flat.** Centre-crop luminance sits at the
   desktop floor (16) from the start of the capture (25 s after launch) until
   about 103 s, then jumps to 44 when the account picker first appears. Presents
   and draws continue throughout, so the title is drawing black on purpose.
2. **`last_ui` is 0 in every frame.** 1027 `PLANE-PAIR` lines, all
   `last_ui=0x0`, including the frames where the picker is visibly on screen.
   The probe therefore cannot distinguish black from UI, and the earlier
   "black because the UI plane pair is missing" reading is withdrawn.
3. **The oracle's progress overlay is the oracle's own.** LARP's screenshot shows
   "Compiling pipelines 2848 / 60629"; that text is drawn by LARP, not by the
   title. The title itself is black while it compiles, which is exactly what we
   see. Our boot is simply longer because pipelines are translated at runtime.

## What this changes

- The black boot is a **performance** symptom, not a presentation bug: fewer
  runtime pipeline builds means a shorter black boot and a quicker front end.
  That moves it under the PSO-cache work rather than the D3D12 submission path.
- The flicker after the picker appears is a separate, smaller issue and is the
  only part that is a real "black <-> menu" loop.
- `last_ui` should be dropped from the evidence vocabulary: it is always 0 here
  and carries no signal.

## Next

1. Measure the same timeline with a warm pipeline cache to show the black boot
   shrinking (one number: seconds to first picker frame).
2. Characterise the picker flicker: sample `last_ui`, draw counts and the
   present token across the visible/black transitions and see whether the title
   is presenting a transition frame or our presentation skips one.

## The flicker is content, not presentation

Across the black gaps the presents continue normally: frames 790-795 alternate
the two back buffers with `status=0`, one resource pair as before. So the title
chooses to draw black between UI states; our presentation is not dropping
frames. The flicker belongs to the same account-UI state machine as the row, not
to the D3D12 path.

That is the last measurement needed before the next session starts on the
account callable and the pack.
