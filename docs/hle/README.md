# HLE provider registry

`crates/riptide-loader/src/hle/` has four opt-in providers. Three are COM-style
objects served by `query_api_impl` only when their environment gate is present:
`crates/riptide-loader/src/hle/xgameruntime.rs:174-274` dispatches XUser,
XGameSave and XNetworking. Virtual input is different: `gameinput.dll` always
exports `GameInputCreate` (`crates/riptide-loader/src/hle/gameinput.rs:1337-1345`),
and its virtual-input methods gate on `RIPTIDE_VINPUT`
(`crates/riptide-loader/src/hle/gameinput.rs:159-161`). This page is the
registry: gate, module, class and interface GUID, vtable arity, implemented
slots, stub slots and default.

## How to read the table

- Slot indices are vtable offsets: 0 `QueryInterface`, 1 `AddRef`, 2 `Release`,
  then the provider methods.
- **Implemented** means the slot performs the method's offline job: it returns
  the provider's data or performs its documented offline action.
- **Stub** means the slot does not implement the method: a `missing::<N>` entry
  (logs and returns `E_NOTIMPL`, `crates/riptide-loader/src/hle/xgameruntime.rs:96-114`),
  a generic placeholder that logs and returns a fixed failure or zero, or a
  dedicated failure handler such as `E_FAIL` or `ERROR_NETWORK_UNREACHABLE`. Deliberate
  offline refusals are counted as stubs because they do not implement the
  operation; the table names them separately where that matters. A dedicated
  handler that returns the method's offline answer, including a correct zero
  such as "not a guest", is implemented.
- Every gate is tested by presence (`std::env::var_os(...).is_some()`), not by
  value. Setting a gate to `0` still enables the provider. Unset is the default.
- The default is off for all four. This page does not change any default.

## Registry

| Provider | Gate | Module and source | Class GUID / interface | Vtable arity | Implemented slots | Stub slots | Default |
|---|---|---|---|---|---|---|---|
| XUser | `RIPTIDE_XUSER` | `crates/riptide-loader/src/hle/xuser.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xuser.rs:659-662`; `VTABLE` at `crates/riptide-loader/src/hle/xuser.rs:671-722`; `GAMERTAG_VTABLE` at `crates/riptide-loader/src/hle/xuser.rs:664-669` | Class `{01ACD177-91F9-4763-A38E-CCBB55CE32E0}` (`crates/riptide-loader/src/hle/xuser.rs:28-33`), answered as both provider and IID; gamertag face `{CEF4FAC0-7676-4A94-A119-4C43F9EB5B74}` (`crates/riptide-loader/src/hle/xuser.rs:34-39`) | 50 main + 4 gamertag | main `23/50`: 0-14, 19-22, 33-34, 42, 47; gamertag `4/4`: 0-3 | main `27/50`: 15-18, 23-32, 35-41, 43-46, 48-49 (7 `missing`, 20 fixed `E_FAIL`); gamertag `0/4` | off |
| XGameSave | `RIPTIDE_XGAMESAVE` | `crates/riptide-loader/src/hle/xgamesave.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xgamesave.rs:661`; `VTABLE` at `crates/riptide-loader/src/hle/xgamesave.rs:665-699` | Class `{704C3F58-E629-4CC2-B197-30511B996FE2}` (`crates/riptide-loader/src/hle/xgamesave.rs:32-37`), IID `{1BFFF3AF-F14A-40A3-8E35-9ADA906593F9}` (`crates/riptide-loader/src/hle/xgamesave.rs:38-43`) | 33 | `22/33`: 0-7, 10, 13-14, 16-18, 20, 23-29 | `11/33`: 8-9, 11-12, 15, 19, 21-22, 30-32 (all `missing`) | off |
| XNetworking | `RIPTIDE_XNETWORKING` | `crates/riptide-loader/src/hle/xnetwork.rs`; `INTERFACES` at `crates/riptide-loader/src/hle/xnetwork.rs:285`; `VTABLE` at `crates/riptide-loader/src/hle/xnetwork.rs:287-309` | Class `{37E56907-2F10-41E8-B72F-36EDB185331A}` (`crates/riptide-loader/src/hle/xnetwork.rs:20-25`), IID `{BF2346B2-39AF-4658-B5EA-44713C7E83B3}` (`crates/riptide-loader/src/hle/xnetwork.rs:26-31`) | 21 | `9/21`: 0-5, 15-17 | `12/21`: 6-7, 8-14, 18-20 (5 `missing`, 6 fixed `ERROR_NETWORK_UNREACHABLE`, slot 8 async) | off |
| virtual input | `RIPTIDE_VINPUT` | `crates/riptide-loader/src/hle/gameinput.rs`; no `INTERFACES` const; `GameInputCreate` export at `crates/riptide-loader/src/hle/gameinput.rs:1337-1345`; `vtable()` at `crates/riptide-loader/src/hle/gameinput.rs:1285-1312`; gate at `crates/riptide-loader/src/hle/gameinput.rs:159-161` | GameInput, no XAPI class (the object is `IGameInput`) | 22 main; device face 22 (`crates/riptide-loader/src/hle/gameinput.rs:512-543`), reading face 25 (`crates/riptide-loader/src/hle/gameinput.rs:545-575`) | `7/22`: 1-6, 9 (4-6 and 9 gated) | `15/22`: 0, 7-8, 10-21 (9 fixed failure, 6 fixed zero) | off |

Slot notes:

- XUser slot 0 accepts the XUser class, `IID_IUNKNOWN`, and the gamertag IID;
  the gamertag object is reached only through that IID
  (`crates/riptide-loader/src/hle/xuser.rs:641-651`). Slot 47
  `XUserIsSignOutPresent` is the dedicated offline false answer, so it is
  implemented. XUser stubs are the 7 `missing` slots 15, 35-38, 48-49 and
  the 20 fixed `E_FAIL` slots 16-18, 23-32, 39-41, 43-46.
- XGameSave stubs are all `missing`: slots 21-22 are the only async read
  pair (`XGameSaveReadBlobDataAsync`/`Result`); 8-9 are quota async/result,
  11-12 delete-container async/result, 15 `EnumerateContainerInfoByName`,
  19 `EnumerateBlobInfoByName`, and 30-32 are the Files folder/result/quota
  (`crates/riptide-loader/src/hle/xgamesave.rs:665-699`).
- XNetworking slot 8 is the async security query (`net_security_async`,
  `crates/riptide-loader/src/hle/xnetwork.rs:149-165`): begin returns `S_OK`
  and `XAsyncGetStatus` reports `E_NETWORK_UNREACHABLE` (a null block is
  `E_INVALIDARG`). Slots 9-14 are the synchronous `net_fail` path
  (`ERROR_NETWORK_UNREACHABLE`, `crates/riptide-loader/src/hle/xnetwork.rs:133-143`);
  slots 6-7 and 18-20 are `missing`. Slot 15 is the connectivity hint
  (`crates/riptide-loader/src/hle/xnetwork.rs:167-192`). Slots 16-17 are the
  connectivity-hint registration and unregistration (`net_register_hint_changed`
  and `net_unregister_hint_changed`,
  `crates/riptide-loader/src/hle/xnetwork.rs:223-258`): registration rejects a
  null token or callback with `E_INVALIDARG` and otherwise writes a unique
  nonzero token; unregistration returns true.
- Virtual input slot 0 is `QueryInterface` and refuses every IID with
  `E_NOINTERFACE`, so it is counted as a stub; slots 1-6 and 9 are the
  implemented entry methods. With the gate absent, slots 4-6 and 9 return
  `E_NOTIMPL` and no device is enumerated (`crates/riptide-loader/src/hle/gameinput.rs:1046-1147, 1248-1261`).
  The 9 fixed-failure stubs are 0, 7, 8, 10, 11, 14, 15, 16 and 20; the 6
  fixed-zero stubs are 12, 13, 17, 18, 19 and 21.

## Behaviour evidence

- XUser: Run 463 (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:8789`)
  with `0494626` established the offline signed-in user; Run 464
  (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:8833`)
  and `1070f17` established change registration; `de9cfbd` keeps the title's
  change callback off unless `RIPTIDE_USER_EVENT` is set.
- XGameSave: Run 465 (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:8891`)
  with `e759957` established the file-backed store; Run 466
  (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:8957`)
  established the async init completion.
- XNetworking: Run 468 (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:9072`)
  with `0c38eb6` established the connectivity hint; Run 558
  (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:15533`)
  with `3c3e082` established the preferred UDP port; `b21a425` pinned
  `ERROR_NETWORK_UNREACHABLE` 1231 (`docs/evidence/2026-12-07/2026-12-07-xnetwork-network-unreachable.md:1-4`).
- Virtual input: Run 478 (`docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md:9698`)
  with `c55b9ec` established the advancing reading stream; `f2cfe52` introduced
  the `RIPTIDE_VINPUT` gate, `2c28b45` made the scripted device pollable and set
  the Y then A button schedule, and `4b896b2` moved the cycle origin to the
  first press and updated the tests.

The gate lines are `crates/riptide-loader/src/hle/xgameruntime.rs:211` (`RIPTIDE_XUSER`), `crates/riptide-loader/src/hle/xgameruntime.rs:229`
(`RIPTIDE_XGAMESAVE`), `crates/riptide-loader/src/hle/xgameruntime.rs:242` (`RIPTIDE_XNETWORKING`) and
`crates/riptide-loader/src/hle/gameinput.rs:159-161` (`RIPTIDE_VINPUT`).

## How to enable for one capture

The gates are read by presence. Use PowerShell from the repository root and
paths you supply. `-Cache` is mandatory. One provider:

```powershell
$env:RIPTIDE_XUSER = "1"
tools/run-bounded.ps1 -Exe "C:\path\to\title.exe" -Cache "C:\path\to\cache" -TimeoutSeconds 90
```

All four together:

```powershell
$env:RIPTIDE_XUSER = "1"
$env:RIPTIDE_XGAMESAVE = "1"
$env:RIPTIDE_XNETWORKING = "1"
$env:RIPTIDE_VINPUT = "1"
tools/run-bounded.ps1 -Exe "C:\path\to\title.exe" -Cache "C:\path\to\cache" -TimeoutSeconds 90
```

Add `-RealDevice` only when you also set `RIPTIDE_NATIVE_PACK` to an existing
pack outside the repository: the launcher refuses a real-device run without it
(`tools/run-bounded.ps1:14-19,244-255`). That pack is user-supplied and stays
outside the repository.

Remove the variables (`Remove-Item Env:RIPTIDE_XUSER`) to return to the default.
No game data is stored in this repository, and this page does not add any. The
defaults stay off: enabling a provider for one capture is an environment change
in that shell, not a code or gate-default change. Scene and `d3d12_xs.rs` gates
are outside this registry.
