command: built LARP from its source tree here (cargo build --release -p larp, 68 s), ran it against the same game files, and captured both front ends; compared API sequences from LARP's own trace log and our loader's probes
date: 2026-12-08
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: LARP reaches the same front end at the title's 30 fps cap; the account picker is normal, two menu entries differ, and the black cycle is the unrendered movie, not a presentation failure
title: Differential trace against LARP: same picker, two missing rows, an unrendered movie

```text
LARP   ACCOUNT PICKER [F]   SCREEN NARRATION (OFF) [B]   PLAYER [Enter]
ours   ACCOUNT PICKER + one pad glyph
both   XUserAddAsync(options=0x1) exactly once; no XUserGetGamertag
LARP   30.2-30.6 fps, 6114 presents/176 s, 3781 cached pipelines skipped
ours   6.6 fps, 2119 runtime shader translations, 3964 PSOs not in the pack
```

# Differential trace against LARP: same picker, two missing rows, an unrendered movie

## What was done

LARP's source tree was built here (`cargo build --release -p larp`, 68 s, shader
replacement compiled by its own `build.rs`) and run against the same game files:

```text
larp.exe run <game_scarlett_master.exe> --execute
LARP_GAME_DIR=<game folder>  LARP_CACHE_DIR/LARP_DATA_DIR=<temp>
LARP_LOG=larp=trace (diagnostics build; release caps at info)
```

It boots, reaches the front end, and holds the title's own frame cap. Our loader
was run with the same title and the same providers, and both windows were
captured by focusing the window handle and recording the desktop with ffmpeg
(`PrintWindow` returns black for our flip-model window).

## Facts established

- **The account picker is not our bug.** LARP shows the same account screen.
  Its extra entries are `SCREEN NARRATION (OFF) [B]` and `PLAYER [Enter]`; ours
  shows neither. LARP's prompts are keyboard caps because its control mode
  defaults to keyboard and mouse; ours shows one gamepad glyph.
- **The user API sequence is identical.** One `XUserAddAsync` with
  `options=0x1`, one `XUserGetId`. Neither title ever calls
  `XUserGetGamertag`, so the `PLAYER` label is not built from the gamertag.
- **The difference is not completion timing or handle lifetime.** LARP completes
  the add at BEGIN and keeps a static handle; our `RIPTIDE_USER_SYNC=1` plus
  `RIPTIDE_USER_STABLE=1` reproduces both, and the screen does not change
  (12 account hits, 0 page activations).
- **The picker API is not the difference.** LARP's `xgameui` also leaves the
  player-picker slot (`0x58`) unimplemented.
- **The two providers we refuse are named.** `03f0fe74…`/`35f07670…` is
  **display**, `3e241977…`/`d722b373…` is **speech**. LARP implements both.
  Speech is the front end's narration setting, which our menu does not list.
  We now serve the speech interface behind `RIPTIDE_SPEECH`; the title calls
  exactly one slot, **9 (`0x48`, create)**, which our stub answers `E_NOTIMPL`.
- **The black cycle is not a present failure.** During the black interval the
  title keeps presenting (status 0, tokens advancing) and keeps drawing
  (draws 2255 -> 4081 over 165 frames, ~4.7 draws/frame), while `PLANE-PAIR`
  reports `last_ui=0x0`. The image is black, not absent.
- **`RIPTIDE_PATCH_MOVIE_LOOP` does not stop the cycle.** With the checked
  `movie-loop-once` deviation applied (`IMAGE-PATCH applied
  id=movie-loop-once`), a 36 s recording still showed a black phase followed by
  the account screen. The intro-movie loop is therefore not the whole story.
- **Performance mechanism.** LARP loads a warm manifest and skips 3781
  pipelines with a blob on disk, holding the 30 fps cap while it compiles the
  rest. Ours translates 2119 shaders at run time and misses 3964 PSOs
  ("not in the pack") in a 190 s run at 6.6 fps.

## Hypotheses, not conclusions

- **Withdrawn:** the `PLAYER` row is *not* absent because the record is empty.
  Read-only probing (UI-MGR `player=`) shows the title itself fills it by frame
  120: handle `0x12bed6f5000`, XUID `0x9000000000001`, one device. The loader's
  earlier note that "the arrival path never stores it for us" does not hold in
  this configuration, and the shim that wrote those fields is unnecessary.
- The remaining candidate is the *input mode*: LARP's default is keyboard and
  mouse (its prompts are `[F] [B] [Enter]`), ours is a pad. Comparing the two
  front ends across different control modes is not like for like, so the next
  measurement runs LARP with `LARP_CONTROLS=pad`.
- The black phase is the title showing its movie with no rendered video planes:
  our loader has no video-plane write-back, while LARP's counters name
  `tex_bink_writeback_frame_planes`. This is consistent with draws continuing
  and the image being black, but it is not yet proven by a positive test.

## The reference in the same control mode

Because LARP's default is keyboard and mouse, the first comparison was not like
for like. Run with `LARP_CONTROLS=pad`, LARP's front end shows the same three
entries with **pad** glyphs:

```text
ACCOUNT PICKER (Y)   SCREEN NARRATION (OFF) (B)   PLAYER (A)
```

So the two rows ours lacks are missing in the same control mode, not because we
report a pad. The trustworthiest target screen is this one.

## Provider work done against that target

- Speech now answers the two slots the title calls - 9 (`create`) and 8
  (`enumerate voices`) - plus close, voices, stream size and data, with a
  zero-byte (silent) stream. The menu still shows no narration row, so the row
  is not gated on those calls succeeding.
- The older gamertag slot `0x78` now serves the getter (the reference serves it
  there). A run with it wired still never calls any gamertag getter, so the name
  is not what gates the row either.
- Both stay behind switches (`RIPTIDE_SPEECH`) and the silent provider is
  labelled interim: it produces no audio.

## The remaining candidate: time

The reference reaches its menu about 8 s after its first present. Ours is at
frame 835 after ~100 s and still shows only the picker prompt, while the
reference's own overlay reports tens of thousands of pipelines to work through.
A long run with a late capture (350 s) is testing whether the rows appear once
the front end finishes its pipeline work; that would make this a performance
question rather than an API one.

## The movie path is not what the black phase is

Two probes named by the static lane were added and run for 1138 frames:
`0x2ef1f4` (the per-decoded-frame Bink call) and `0x442f760` (the writeback the
movie step runs when `[player+0x1b8] == 1`). **Neither fired**, and the existing
movie-step hook `0x2ef0e0` did not fire either. So in this configuration the
black phase is not that movie player at all.

What the black phase does show, measured earlier: presents succeed, draws
continue (~4.7 per frame), and `PLANE-PAIR` reports `last_ui=0x0`.

## One cause now explains both symptoms

**Correction:** the account hook printed 12 lines because that was its cap, not
because the count is 12. The probe now prints a growth curve (first four, then
every fiftieth), so the total can be read without mistaking a cap for a count.
The retry-loop reading is therefore *not yet established*; it is the hypothesis
the growth curve will settle. What stands: the front end alternates between a
black frame and the account screen, and the `PLAYER` row never appears.

The complete content-failure list is a single optional file
(`platform:/data/effects/animimgfilters.zmt`), so content is not the cause.

The next probe logs the token slots (`XUserGetTokenAndSignatureAsync`,
`...Utf16Async`, `XUserGetMsaTokenSilentlyAsync`), which the loader answered
with a silent `E_FAIL`. A title that retries a failed token fetch would look
exactly like this loop.

## Correction: the row-setter measurement was void

The earlier line "the row's name/visibility setters never run" came from a run
that reached only frame 113 and had **zero** account hits - the old crash
ended it before any account code ran. It proves nothing and is withdrawn.

The guard is now known from the disassembly of `0x27ee380`:

```text
0x27ee3d7  call 0x27ee2a0          ; poll the current name
0x27ee3dc  mov  rax,[rdi]
0x27ee3df  cmp  rax,[rsi+0x78]     ; same as the cached name?
0x27ee3e3  je   0x27ee475          ; yes: skip the setters
0x27ee3e9  mov  [rsi+0x78],rax
0x27ee3f6  call 0x2391b70          ; set name
0x27ee3fc..0x27ee418               ; value/state setters, unconditional
```

So the setters are skipped only when the polled name has not changed; the first
update must call them. A run with both the account hooks and the row hooks is
measuring the counts, which is the observation the earlier claim lacked.

## Next

1. Read the local-player record with the new UI-MGR `player=` fields (read only).
2. Implement speech `create` (slot 9) and see whether the narration row appears.
3. Implement or stub the video-plane write-back and re-record the black phase.
4. Add a persistent PSO cache and measure the miss rate.
