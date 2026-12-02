# 0009: The input object is a boot instrument until input is real

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0006 (GameInput #1 is ours), ADR 0008 (dynamic dependencies)

## Context

Live run 4 reached `GameInputCreate` before the world. The title checks the HRESULT
and asserts on failure at `game_scarlett_master.exe+0x5925915`; the call site is
`+0x59258c8` and the call is `GameInput.dll #1`. With the import trap returning
`E_NOTIMPL`, boot stops there.

`GameInputCreate` is not a function that can honestly fail while the title is alive:
the title treats a failed create as fatal. But the full input layer (devices, readings,
callbacks, XInput/HID/WinRT) is a large module. Porting it in one step would mix the
boot requirement with input policy and delay every later loader result.

## Decision

### 1. Create succeeds with a real COM object

`GameInputCreate` returns `S_OK` and a pointer to a static object whose first word is a
22-slot table matching the console `IGameInput` layout. `QueryInterface` clears its out
pointer and returns `E_NOINTERFACE` (logging the IID once), `AddRef` returns 1 and
`Release` returns 0. `GetCurrentTimestamp`-style timestamp returns microseconds from
`GetTickCount64`. The object lifetime is the process; it is never freed.

This is a real object, not a fake success: reference counting and interface identity
behave as the title expects.

### 2. Every input method fails by name

Reading, registration, device lookup, dispatcher, aggregate, OEM and focus slots all
log

```text
MISSING-GAMEINPUT <method> from <module>+0x<rva> -> <failure>
```

once per method and return a failure of the right shape: `E_NOTIMPL` for an HRESULT,
zero for a pointer, count or void. No input reading, device or callback is fabricated.
A caller that ignores the failure sees zero/null, never invented input.

### 3. The object is a boot instrument, not the input architecture

The object exists to get past the create check and to name the first input method the
title actually uses. It must not become the seam everything else is built on: no game
logic may depend on it, and each slot is replaced by a real implementation as a live
run names it. The final input layer owns device enumeration, readings and callbacks;
this table is deleted then.

### 4. Failure stays loud

A missing method logs with its caller. A missing interface logs its IID. A null or
`E_NOTIMPL` is never counted as an implementation in the loader report.

## Consequences

- Run 5 gets past `GameInputCreate` and names the first input method, or another assert
  if the title checks object contents beyond the vtable.
- `GameInput.dll #1` moves from the missing list to HLE, with the existing
  `GameInputCreate` signature claim.
- The input policy (`one pad`, XInput/HID mapping, callbacks) is still ahead and is not
  implied by this object.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-4.md` (create call, assert site,
  disassembly).
- `victory-hle/src/modules/gameinput.rs:765-777` (create), `:1099-1122` (vtable order).
- `crates/riptide-loader/src/hle/gameinput.rs`.
