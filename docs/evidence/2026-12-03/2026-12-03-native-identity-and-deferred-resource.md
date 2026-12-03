# The reporter's int3 was the sandbox check; the original fault is a deferred resource

**Runs 173-182, 2026-12-03.**

## The int3 was the reporter, not the cause

Run 173 (300 s bound) ended at 22.2 s with 2 presents. The minidump's
`STATUS_BREAKPOINT` was at title RVA `0x3dda76b`, `Game State: Game Init,
Frame: 0`. The breakpoint is inside the title's sandbox tag check: a
`strncmp` against `RETAIL` / `CERT` / `RKTR.99` / `CERT.DEBUG`, whose buffer
comes from `QueryApiImpl(XSystemImpl e349bd1a…, IXSystemImpl5 1861cf2e…)` →
`XSystemGetXboxLiveSandboxId`. The loader returned `NOT_SUPPORTED`, the
reporter's own field was empty, and it trapped. **The int3 was the reporter;
the dump's Game State is authoritative.**

## The real identity values

From the title's own package:

- `MicrosoftGame.Config`: `<TitleId>7952987A</TitleId>`, Identity
  `RockstarGamesInc.28872443D20A7`, Version `1.0.2.1`, the executable's
  `TargetDeviceFamily="Scarlett"`.
- `appxmanifest.xml`: `Microsoft.GameOs Version="10.0.18362.0"`.

From the reference's offline retail console
(`mandy/d3d12/crates/leonida-hle/src/modules/xsystem.rs`): console id
`00000000000000000000000000000000000001`, sandbox `RETAIL`, app-specific
device id `VkljdG9yeSBvZmZsaW5lIGRldmljZSBpZGVudGl0eSE=`.

The loader now serves:

- `XSystemImpl` (iids `6fd71f09` and `1861cf2e`): console id, sandbox,
  app-specific device id;
- `XSystemAnalyticsImpl` (`b884675d`): OS `10.0.18362.0`, hosting OS
  `10.0.18362.0`, family `Scarlett` (the config's `TargetDeviceFamily`),
  form `Xbox Series X` (Anaconda);
- `XGameImpl3` (`973a344e` / `2549f142`): `XGameGetXboxTitleId` from
  `MicrosoftGame.Config`.

The runner passes the title folder (`set_title_dir`), so the values are read at
runtime, not hardcoded. Run 175's reporter fields fill:

```text
TitleID: 7952987a
xbox.id: 00000000000000000000000000000000000001
xbox.family: Scarlett
xbox.os.version: 10.0.18362.0
Sandbox: RETAIL
```

## The original fault: the null resource getter

With the identity filled, the title still stopped at Game Init / Frame 0. The
minidump's exception is now the title's own null check:

```text
0xcc2834 (or 0x5707b8c earlier)
  call 0x145204e60        ; thunk to 0x34beb0
  test rax, rax
  je   int3
```

Inside `0x34beb0`, `call 0x2478140` fails, the getter returns null, and the
title's `int3` fires. The stack is the title's resource/streaming getter:
`0xcc2834`, `0xcc2614`, `0xcc250b`, `0xcc3c36`, `0x570627f`, `0x5705c0d`,
`0xcba7f1`, `0x56fdc26`.

The resource cause:

- A 2048×8192 format-53 UAV texture at `0xfa4400000` is outside the registered
  page pool (end `0xfa2400000`) but its xmem page is **Committed** (backing
  187405). The loader now creates it from the committed page and the resource
  record (`D3D12-PAGE-POOL committed …`, named deviation).
- The next resource is the 1024×4096 depth texture at `0xdae7f0000`
  (`dimension=3` is **Texture2D**, format 53, flags `0x800002` → host `0x2`).
  `host CreateCommittedResource` returns `E_INVALIDARG`, so the title's getter
  returns null and asserts at `0xcc2834`. The reference's `host_texture_as`
  also refuses this console depth format; it hands the resource object out
  lazily and the views/draws it cannot host are skipped. Our loader returns
  `E_NOTIMPL` and the title's resource pointer is null.

## Attempts and why they were reverted

- **Clear-value format conversion** (`host_desc.format` in the clear's first
  word): made the `0xdaeff0000` format-86 texture host-backed, but regressed an
  early resource (0 presents, access violation at `0x14a6639`); reverted.
- **Handing out the title resource with a null host copy**: advanced to 97/98
  presents, but the unhosted resource's views/commands removed the device
  (`0x887A0005`, reason `0x887A0001`); reverted to keep `removed=0`.
- **Dropping `ALLOW_RENDER_TARGET` for a "3D" texture**: `dimension=3` is
  D3D12's `TEXTURE2D`, not `TEXTURE3D`; the drop regressed System Init (0
  presents) and the depth-target unit test; reverted.

## Current state (run 182)

```text
presents=61  removed=0  draws=0  SetPipelineState=0  draw-capable=0
Game State: Game Init, Frame 0
Game Environment: prod, Sandbox: RETAIL, TitleID: 7952987a
minidump: STATUS_BREAKPOINT at title RVA 0xcc2834
```

The title does not yet pass Game Init/Frame 0. The next gate is the unhostable
depth format-53 resource and the reference's lazy-null host plus skipped
views/draws, so the host does not remove the device. Draw and PSNR remain
behind that.

## Rules kept

- Real identity from the package/config; the reference's offline console
  values are named, not invented.
- The committed-page deviation is named; no resource is fabricated.
- Pack/profile, slot pin, allocator fix, flag-1 deviation, `#52`, colour twin,
  placed contents, `#344`, `#447` and the debug-layer gap unchanged.
- No draw or readback was fabricated; `#88` stays open.
