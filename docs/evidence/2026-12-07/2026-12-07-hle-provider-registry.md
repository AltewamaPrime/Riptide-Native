command: python tools/citation-check.py; python tools/citation-check.py --path docs/hle/README.md; python tools/anchor-check.py; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict; powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict; python tools/payload-guard.py --diff-from upstream/master; git diff --check; git diff --cached --check
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; AMD Radeon(TM) Graphics; rustc 1.98.1 (48a229cea 2026-09-01); no GPU workload and no title launch
result: docs/hle/README.md is a registry for the four env-gated HLE providers, with one row per provider, current-checkout file:line citations for every INTERFACES const or GameInput export and every vtable, slot counts verified against the cited slices, all four gates confirmed in the source, and citation, anchor, evidence-index, evidence-check, payload-guard and git diff checks clean; the independent review's findings were fixed and the re-review passed; no .rs file changed and no gate default changed
title: Add the HLE provider registry (docs/hle/README.md) (#930, claim #1349)

# Add the HLE provider registry (docs/hle/README.md) (#930, claim #1349)

`docs/hle/README.md` is new. It has one row each for XUser
(`RIPTIDE_XUSER`), XGameSave (`RIPTIDE_XGAMESAVE`), XNetworking
(`RIPTIDE_XNETWORKING`) and virtual input (`RIPTIDE_VINPUT`), with the gate,
module, class/interface GUID, vtable arity, implemented slots, stub slots and
default. Every row cites the `INTERFACES` const and the vtable slice in the
current checkout. `gameinput.rs` has no `INTERFACES` const, so its row cites
the `GameInputCreate` export and `vtable()` instead.

The line numbers were taken from `094da7b` plus the current working tree. The
issue text's `xnetwork.rs` line numbers are stale because `897ad61` changed the
module; the registry uses `xnetwork.rs:226` and `xnetwork.rs:228-250`.

## Gate existence

Every gate is read by presence:

```text
$ git grep -n -E "RIPTIDE_(XUSER|XGAMESAVE|XNETWORKING|VINPUT)" -- crates/riptide-loader/src/hle
crates/riptide-loader/src/hle/gameinput.rs:145:// ---- Virtual pad (`RIPTIDE_VINPUT`): a connected gamepad with a scripted press ----
crates/riptide-loader/src/hle/gameinput.rs:160:    std::env::var_os("RIPTIDE_VINPUT").is_some()
crates/riptide-loader/src/hle/gameinput.rs:163:/// `RIPTIDE_VINPUT_DEVICE=gamepad` advertises only the gamepad kind, so the
crates/riptide-loader/src/hle/gameinput.rs:166:const VINPUT_DEVICE_ENV: &str = "RIPTIDE_VINPUT_DEVICE";
crates/riptide-loader/src/hle/gameinput.rs:181:/// `RIPTIDE_VINPUT_DEVICE=gamepad-read`: keep both registrations so the title's
crates/riptide-loader/src/hle/gameinput.rs:193:/// `RIPTIDE_VINPUT_UINAV=gamepad`: serve a gamepad UI-navigation state.
crates/riptide-loader/src/hle/gameinput.rs:203:    let setting = std::env::var("RIPTIDE_VINPUT_UINAV").ok();
crates/riptide-loader/src/hle/gameinput.rs:288:/// `RIPTIDE_VINPUT_KEYS=sweep` selects the keyboard sweep; any other value
crates/riptide-loader/src/hle/gameinput.rs:295:    let setting = std::env::var("RIPTIDE_VINPUT_KEYS").ok();
crates/riptide-loader/src/hle/gameinput.rs:346:/// `RIPTIDE_VINPUT_KEYS=sweep`: one key at a time, down then up, so a menu
crates/riptide-loader/src/hle/gameinput.rs:598:/// `RIPTIDE_VINPUT_NOKEYS` keeps the device, the readings and the stream but
crates/riptide-loader/src/hle/gameinput.rs:602:    std::env::var_os("RIPTIDE_VINPUT_NOKEYS").is_none()
crates/riptide-loader/src/hle/gameinput.rs:1837:        // RIPTIDE_VINPUT_NOKEYS path: the device and the stream exist, but the
crates/riptide-loader/src/hle/xgameruntime.rs:209:    // The XUser provider is served only on request (`RIPTIDE_XUSER`), so the
crates/riptide-loader/src/hle/xgameruntime.rs:211:    if std::env::var_os("RIPTIDE_XUSER").is_some()
crates/riptide-loader/src/hle/xgameruntime.rs:228:    // The XGameSave provider is served only on request (`RIPTIDE_XGAMESAVE`).
crates/riptide-loader/src/hle/xgameruntime.rs:229:    if std::env::var_os("RIPTIDE_XGAMESAVE").is_some()
crates/riptide-loader/src/hle/xgameruntime.rs:241:    // The XNetworking provider is served only on request (`RIPTIDE_XNETWORKING`).
crates/riptide-loader/src/hle/xgameruntime.rs:242:    if std::env::var_os("RIPTIDE_XNETWORKING").is_some()
crates/riptide-loader/src/hle/xgamesave.rs:1://! The `XGameSave` provider, served offline only when `RIPTIDE_XGAMESAVE` is
crates/riptide-loader/src/hle/xgamesave.rs:113:    let base = std::env::var_os("RIPTIDE_XGAMESAVE_DIR")
crates/riptide-loader/src/hle/xgamesave.rs:608:/// Served by `query_api_impl` only when `RIPTIDE_XGAMESAVE` is set.
crates/riptide-loader/src/hle/xgamesave.rs:667:        unsafe { std::env::set_var("RIPTIDE_XGAMESAVE_DIR", &root) };
crates/riptide-loader/src/hle/xnetwork.rs:1://! The `XNetworking` provider, served offline only when `RIPTIDE_XNETWORKING`
crates/riptide-loader/src/hle/xnetwork.rs:225:/// Served by `query_api_impl` only when `RIPTIDE_XNETWORKING` is set.
crates/riptide-loader/src/hle/xuser.rs:1://! The `XUser` provider, served offline only when `RIPTIDE_XUSER` is set: one
crates/riptide-loader/src/hle/xuser.rs:613:/// `RIPTIDE_XUSER` is set.
```

The four gate reads are `xgameruntime.rs:211` (XUser), `xgameruntime.rs:229`
(XGameSave), `xgameruntime.rs:242` (XNetworking) and `gameinput.rs:160`
(virtual input). The other matches are per-provider tuning variables and
module comments, not gates.

## Slot verification

Two temporary parsers checked the source vtables and parsed the table cells
back out of the README. Output:

```text
$ python C:\Users\Usuario\AppData\Local\Temp\opencode\hle_vtable_check.py
XUser main: 50 slots; implemented 21; stubs 29; fixed failure 20
XUser gamertag: 4 slots; implemented 4; stubs 0
XGameSave: 33 slots; implemented 19; stubs 14; fixed failure 0
XNetworking: 21 slots; implemented 7; stubs 14; fixed failure 7
virtual input: 22 slots; implemented 7; stubs 15; fixed failure 9
all slot sets match docs/hle/README.md

$ python C:\Users\Usuario\AppData\Local\Temp\opencode\hle_readme_table_check.py
XUser: table implemented 21; table stubs 29; source match
XGameSave: table implemented 19; table stubs 14; source match
XNetworking: table implemented 7; table stubs 14; source match
virtual input: table implemented 7; table stubs 15; source match
README table slot sets match the source vtables
```

## Docs gates

```text
$ python tools/citation-check.py
citation-check: checked 446 citation(s) in 24 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/citation-check.py --path docs/hle/README.md
citation-check: checked 39 citation(s) in 1 file(s); 0 problem(s); allowlist 0 entries, 0 stale

$ python tools/anchor-check.py
anchor-check: checked 50 anchor link(s) in 429 file(s); 0 problem(s); skipped 30 out-of-scope link(s)

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-index.ps1 -Check -Strict
docs/evidence/INDEX.md is up to date

$ powershell -NoProfile -ExecutionPolicy Bypass -File tools/evidence-check.ps1 -Check -Strict
checked 361 evidence files in strict mode; 0 missing; allowlist 143 entries, 0 stale

$ python tools/payload-guard.py --diff-from upstream/master
payload-guard: checked 3 path(s); 0 problem(s)

$ git diff --check
(exit 0)

$ git diff --cached --check
(exit 0)
```

## Review

An independent reviewer checked the table slot by slot and the evidence lines.
The first pass found four real issues: the examples omitted the mandatory
`-Cache` and the `RIPTIDE_NATIVE_PACK` condition, one sentence overstated what
the runner receives, the intro said all four providers are served by
`query_api_impl`, and the stub definition's fixed-zero rule misclassified XUser
slot 47. It also raised four wording nits: the XGameSave stub list, the VInput
schedule attribution, the `IID_IUNKNOWN` note and the gate scope in the VInput
row. All were fixed in the current README; the re-review returned PASS. The
gates below were rerun after the fixes.

## Scope

Changed:

- `docs/hle/README.md` (new registry)
- `docs/evidence/2026-12-07/2026-12-07-hle-provider-registry.md` (this file)
- `docs/evidence/INDEX.md` (regenerated)

No `.rs` file changed, no gate default changed, no game data, and no title or
GPU workload was started.
