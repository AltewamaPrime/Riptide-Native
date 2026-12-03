# Present plane vs the format-28 draw target (run 50)

Read-only analysis (R1, claim #512, issue #511). Logs: `%TEMP%\opencode\riptide-wall-50`
(`stderr.log`, `wall-report.md`, `cache\temp\run-*\crash.log`); static title code via
Ghidra 12.1.4 headless and capstone; the binary was never executed.

## Result

The title creates and clears two **present planes** and presents plane A. The 97 UI
draws bind a **different offscreen format-28 target**. There is no title-side copy from
that offscreen target to either present plane. The zero present is content, not a
readback or fence fault.

## Resource map

| role | title VA | host pointer | record | evidence |
| --- | --- | --- | --- | --- |
| present plane A | not logged | `0x209ba2ee2d0` | 3840x2160 fmt 28, `CreateCommittedResource3`, layout COMMON | `stderr.log:5082`, wrapper `:11307` |
| present plane B | not logged | `0x209dcc4fe60` | same | `stderr.log:5091` |
| draw target (offscreen) | `0xd5d6a0000` | `0x20c2e13f300` | 3840x2160 fmt 28, page-pool, `console_layout=0`, `initial_layout=0x6`, `watch=false` | request `:6779`, backing `:6793`, RTV `:6795` |
| hidden swapchain | n/a | not logged | 3840x2160 fmt 28, 2 buffers | `stderr.log:11350` |
| present readbacks | n/a | `0x20c29985910`, `0x20b8d08bc10` | 33,177,600 bytes each | `stderr.log:11375` |

The present planes come from `CreateCommittedResource3` at title return `+0x193E1BA`
(device slot 127). The offscreen is a separate page-pool allocation, not either plane.

## First divergence

Frame 1: present plane A is cleared to `[0,0,0,0]` (`stderr.log:6196-6198`) before the
offscreen exists (`:6779`); plane B is cleared (`:107738-107739`); `OMSetRenderTargets`
transitions the **offscreen** `0x20c2e13f300` `0->4` (`:107746`); `DrawInstanced(3,1,0,0)`
follows (`:107748`). `PresentX` then presents plane A (`:11307`), and the readbacks are
the all-zero buffer: `nonzero=0`, `equal=true`, `psnr_db=inf`, hash `0x7f2c361deb0f2325`.
`copies=0` in `D3D12-STREAM` refers to title lists only; the present copy is on the
loader's own list (`:11375`, `:12039`). No title list copies the offscreen to a present
plane, and no copy method is missing.

## RTVs and clears

The two present RTVs are `0x20a7ae92010` and `0x20a7ae92030`, created at
`stderr.log:5085-5086` and `:5094-5095`, resolving to the present planes. The clear
builds a scratch RTV from the title's stored words (`0x1c = 28`) in a 64-entry heap
(`:6197-6198`). The offscreen RTV is created at `:6795`; `OMSetRenderTargets` resolves
the title handle through `RTV_RESOURCES` to `0x20c2e13f300` (`:107746`).

## Proven / inferred / not proven

- **Proven:** the planes are separate textures; the clears target the planes; present
  copies from the plane; the draw bind is the offscreen; no title-side copy exists;
  both readbacks are zero.
- **Inferred:** all 97 draws bind the offscreen (one logged transition plus the draw and
  slot-70 correlation); the frame is incomplete at Game Init and a later composite would
  connect the offscreen to a present plane. Not observed.
- **Not proven:** the offscreen creator RVA (the resource/page-pool lines carry no
  `from=`); the PresentX/clear/draw call-site RVAs (static scans are not unique); the
  offscreen RTV view format (`rtv=87` in PSO logs vs resource `format=28`, not explained
  by `TARGET_STAND_INS`); the slot-70 `+0x200` field.

## Missing observations (why this stops)

1. Per-draw resolved RTV (`RTV_RESOURCES`) or a RenderDoc/PIX capture of frame 1: prove
   every draw targets the offscreen and none targets a present plane.
2. A GPU readback of `0x20c2e13f300` / title VA `0xd5d6a0000` after frame 1: separate
   "draws are fine, composite is missing" from "draws write nothing" (the `rtv=87` vs
   `format=28` question).
3. Log-only: add `describe_caller()` to the `D3D12-RESOURCE request` / `D3D12-PAGE-POOL`
   line for `0xd5d6a0000` and to the present/clear/draw handlers, and name the offscreen
   creator and the call-site RVAs.
