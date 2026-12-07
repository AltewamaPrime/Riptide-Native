# GameInput provider: a scripted console input device

Status: implemented on `research/483-pso-gap` at 39ab52f
(`crates/riptide-loader/src/hle/gameinput.rs`, 879 lines, 11 tests),
env-gated `RIPTIDE_VINPUT` (off by default). It is not on `master` at
1c2417e: master carries the 256-line boot object (5 tests). The branch
tip (83dca76) keeps every ABI fact below and adds the advancing reading
stream (1103 lines, 15 tests); the line numbers here cite 39ab52f, the
snapshot #975 counts.
Date: 2026-12-05

## Why

`GameInputCreate` is ordinal 1. The title calls it before the world and
treats a failed create as fatal, so the export returns `S_OK` and a real
static COM object with the console's 22-slot `IGameInput` layout
(`gameinput.rs:668-679`). The title's player-select prompt is input-gated,
and the reference saw it need many slow presses. The provider serves one
connected pad and a scripted key press through the same GameInput path, so
the input calls can be exercised offline without hardware or game data.

## Scope

- Entry object: `IGameInput` 22 slots (`gameinput.rs:639-666`). Slots 4,
  5, 6 and 9 are the virtual reading and device entries; the rest keep the
  boot object's stub result and are logged once per method
  (`gameinput.rs:47-63, 116-137`).
- Device face: `IGameInputDevice` 22 slots, `GetDeviceInfo` at 3
  (`gameinput.rs:306-337`).
- Reading face: `IGameInputReading` 25 slots, `GetInputKind` at 3,
  `GetGamepadState` at 22, `GetUiNavigationState` at 24
  (`gameinput.rs:339-373`).
- One scripted timeline: Start+A held from 2 s, Enter+Space for
  [2.00 s, 2.05 s), USB HID usages (`gameinput.rs:165-235`).
- Gate: `RIPTIDE_VINPUT` is read by presence (`gameinput.rs:151-153`).
  With it unset, the virtual entries return `E_NOTIMPL` and no device is
  enumerated (`gameinput.rs:531-637`). With it set, `RegisterDeviceCallback`
  enumerates one connected device synchronously.

## Interface surface

The entry object is the boot instrument. Slots 0-2 are
`QueryInterface`, `AddRef` and `Release`; slot 3 is
`GetCurrentTimestamp` (`gameinput.rs:642-645`).
`create_returns_an_object_with_the_console_table` pins its table and slots
1 and 2 (`gameinput.rs:710-723`). These slots replace the following
`IGameInput` entries:

| slot | `IGameInput` method | provider entry | code |
|---:|---|---|---|
| 4 | `GetCurrentReading` | `virt_current_reading` | `gameinput.rs:646` |
| 5 | `GetNextReading` | `virt_next_reading` | `gameinput.rs:647` |
| 6 | `GetPreviousReading` | `virt_previous_reading` | `gameinput.rs:648` |
| 9 | `RegisterDeviceCallback` | `virt_register_device` | `gameinput.rs:651` |

Slots 7, 8, 10-21 keep `temporal_reading`, `register_reading`,
`register_guide`, `register_keyboard`, `stop_callback`,
`unregister_callback`, `create_dispatcher`, `create_aggregate`,
`find_by_id`, `find_by_object`, `find_by_handle`, `find_by_string`,
`enable_oem` and `set_focus_policy` (`gameinput.rs:116-137, 639-666`).
The macro's result is `E_NOTIMPL` for most of them and 0 for the
stop/unregister/find/set-focus entries (`gameinput.rs:128-137`).

### `IGameInputDevice` (22 slots)

The table is `DEVICE_VTABLE` (`gameinput.rs:264, 306-337`).
`the_vtables_have_the_reference_shapes` asserts length 22 and slot 3
`GetDeviceInfo`; slot 21 is the last entry (`gameinput.rs:824-840`).

| slot | method | behavior | code |
|---:|---|---|---|
| 0 | `QueryInterface` | shares `reading_query_interface` | `gameinput.rs:311` |
| 1 | `AddRef` | 1 | `gameinput.rs:312` |
| 2 | `Release` | 0 | `gameinput.rs:313` |
| 3 | `GetDeviceInfo` | 320-byte info pointer | `gameinput.rs:314, 504-506` |
| 4 | `GetDeviceStatus` | `DEVICE_CONNECTED` (1) | `gameinput.rs:315, 514-516` |
| 5 | `GetBatteryState` | full, status 3 | `gameinput.rs:316, 517-530` |
| 6 | `CreateForceFeedbackEffect` | `E_NOTIMPL` | `gameinput.rs:317` |
| 7 | `IsForceFeedbackMotorPoweredOn` | 0 | `gameinput.rs:318` |
| 8 | `SetForceFeedbackMotorGain` | no-op | `gameinput.rs:319` |
| 9 | `SetHapticMotorState` | `E_NOTIMPL` | `gameinput.rs:320` |
| 10 | `SetRumbleState` | no-op | `gameinput.rs:321` |
| 11 | `SetInputSynchronizationState` | no-op | `gameinput.rs:322` |
| 12 | `SendInputSynchronizationHint` | no-op | `gameinput.rs:323` |
| 13 | `PowerOff` | no-op | `gameinput.rs:324` |
| 14 | `CreateRawDeviceReport` | `E_NOTIMPL` | `gameinput.rs:325` |
| 15 | `GetRawDeviceFeature` | `E_NOTIMPL` | `gameinput.rs:326` |
| 16 | `SetRawDeviceFeature` | `E_NOTIMPL` | `gameinput.rs:327` |
| 17 | `SendRawDeviceOutput` | `E_NOTIMPL` | `gameinput.rs:328` |
| 18 | `SendRawDeviceOutputWithResponse` | `E_NOTIMPL` | `gameinput.rs:329` |
| 19 | `ExecuteRawDeviceIoControl` | `E_NOTIMPL` | `gameinput.rs:330` |
| 20 | `AcquireExclusiveRawDeviceAccess` | 0 | `gameinput.rs:331` |
| 21 | `ReleaseExclusiveRawDeviceAccess` | no-op | `gameinput.rs:332` |

### `IGameInputReading` (25 slots)

The table is `READING_VTABLE` (`gameinput.rs:266, 339-373`).
`the_vtables_have_the_reference_shapes` asserts length 25 and slots 3, 14,
15, 22 and 24 (`gameinput.rs:832-840`).

| slot | method | behavior | code |
|---:|---|---|---|
| 0 | `QueryInterface` | `IID_IGameInputReading` and the zero IID return the reading | `gameinput.rs:344, 375-396` |
| 1 | `AddRef` | 1 | `gameinput.rs:345` |
| 2 | `Release` | 0 | `gameinput.rs:346` |
| 3 | `GetInputKind` | last requested kind, default `KEYBOARD_KIND` (0x10) | `gameinput.rs:347, 397-400` |
| 4 | `GetSequence` | 0 | `gameinput.rs:348, 401-403` |
| 5 | `GetTimestamp` | `GetTickCount64` * 1000 | `gameinput.rs:349, 404-406` |
| 6 | `GetDevice` | the device object | `gameinput.rs:350, 407-412` |
| 7 | `GetRawReport` | 0 | `gameinput.rs:351, 413-415` |
| 8 | `GetAxisCount` | 0 | `gameinput.rs:352` |
| 9 | `GetAxisState` | 0 | `gameinput.rs:353` |
| 10 | `GetButtonCount` | 0 | `gameinput.rs:354` |
| 11 | `GetButtonState` | 0 | `gameinput.rs:355` |
| 12 | `GetSwitchCount` | 0 | `gameinput.rs:356` |
| 13 | `GetSwitchState` | 0 | `gameinput.rs:357` |
| 14 | `GetKeyCount` | 2 inside [2.00 s, 2.05 s), else 0 | `gameinput.rs:358, 419-430` |
| 15 | `GetKeyState` | writes 12-byte key states, zeroes each slot | `gameinput.rs:359, 431-467` |
| 16 | `GetMouseState` | 0 | `gameinput.rs:360` |
| 17 | `GetTouchCount` | 0 | `gameinput.rs:361` |
| 18 | `GetTouchState` | 0 | `gameinput.rs:362` |
| 19 | `GetMotionState` | 0 | `gameinput.rs:363` |
| 20 | `GetArcadeStickState` | 0 | `gameinput.rs:364` |
| 21 | `GetFlightStickState` | 0 | `gameinput.rs:365` |
| 22 | `GetGamepadState` | 28-byte state, buttons from the timeline | `gameinput.rs:366, 471-496` |
| 23 | `GetRacingWheelState` | 0 | `gameinput.rs:367` |
| 24 | `GetUiNavigationState` | returns 1, writes 0 | `gameinput.rs:368, 497-503` |

## Struct layouts

### `GameInputDeviceInfo`: 320 bytes

The provider does not declare a Rust struct. `vinput_info` builds a
`Box<[u8; 320]>` and writes fields at fixed offsets (`gameinput.rs:273-304`).
`the_device_info_and_callback_are_abi_safe` reads the full 320 bytes and
asserts each offset below (`gameinput.rs:796-822`).

| offset | field | value | code |
|---:|---|---|---|
| 0 | `infoSize` (u32) | 320 | `gameinput.rs:292` |
| 104 | `supportedInput` (u32) | `GAMEPAD | KEYBOARD` = 0x00040010 | `gameinput.rs:293` |
| 256 | `gamepadInfo` (pointer) | 56-byte zeroed buffer | `gameinput.rs:294` |
| 272 | `uiNavigationInfo` (pointer) | 84-byte zeroed buffer | `gameinput.rs:295` |
| 296 | `displayName` (pointer) | 16-byte `GameInputString` | `gameinput.rs:296` |

The three pointers at 256, 272 and 296 are 8-byte values; the test reads
them as little-endian `u64` and requires each to be non-null
(`gameinput.rs:813-816`). `displayName` points to a 16-byte
`GameInputString`: `sizeInBytes` 13 at 0, `codePointCount` 12 at 4, and
the `data` pointer at 8, which the test follows and requires non-null
(`gameinput.rs:284-291, 817-821`). Leaving these pointers NULL made the
title dereference them in its device callback (`gameinput.rs:269-272`,
evidence Run 470).

### `GameInputKeyState`: 12 bytes

`KeyState` is `#[repr(C)]` (`gameinput.rs:203-210`). The 12-byte stride is
the ABI: with an 8-byte stride the reader takes `virtualKey` from the next
key's `scanCode` (`gameinput.rs:198-202`). The test asserts the size and
every byte range (`gameinput.rs:859-878`).

| offset | field | type | code |
|---:|---|---|---|
| 0 | `scanCode` | u32 | `gameinput.rs:206` |
| 4 | `codePoint` | u32 | `gameinput.rs:207` |
| 8 | `virtualKey` | u8 | `gameinput.rs:208` |
| 9 | `isDeadKey` | u8 | `gameinput.rs:209` |
| 10 | tail padding | 2 bytes | `gameinput.rs:198-202` |

The key codes are USB HID usages, not PS/2 set-1: Enter 0x28, Space
0x2C, W 0x1A, A 0x04 (`gameinput.rs:181-193`). The test asserts Enter and
Space and the W/A constants (`gameinput.rs:854-856`). `codePoint` is
0x0D / 0x20 and `virtualKey` is VK_RETURN 0x0D / VK_SPACE 0x20
(`gameinput.rs:212-225`).

### `GameInputDeviceCallback`: six arguments

`DeviceCallback` is `extern "system" fn(u64, *mut c_void, *mut c_void,
u64, u32, u32)` (`gameinput.rs:257`):

| # | argument | type |
|---:|---|---|
| 1 | `token` | u64 |
| 2 | `context` | `*mut c_void` |
| 3 | `device` | `*mut c_void` |
| 4 | `timestamp` | u64 |
| 5 | `currentStatus` | u32 |
| 6 | `previousStatus` | u32 |

`deliver_device` passes `previousStatus = 0` (`gameinput.rs:600-609`).
The test declares a six-argument `test_callback`, calls `deliver_device`,
and reads the token and device (`gameinput.rs:782-802`). The sixth
argument is the reference ABI; a five-argument callback leaves the last
status outside the call (historical Run 470 evidence on
`research/483-pso-gap`; not in the master evidence file).

### `RegisterDeviceCallback`: seven arguments

`virt_register_device` (`gameinput.rs:611-620`) is installed at
`IGameInput` slot 9 (`gameinput.rs:651`):

| # | argument | type | code |
|---:|---|---|---|
| 1 | `device` | `*mut c_void` | `gameinput.rs:613` |
| 2 | `inputKind` | u32 | `gameinput.rs:614` |
| 3 | `statusFilter` | u32 | `gameinput.rs:615` |
| 4 | `enumerationKind` | u32 | `gameinput.rs:616` |
| 5 | `context` | `*mut c_void` | `gameinput.rs:617` |
| 6 | `callbackFunc` | `Option<DeviceCallback>` | `gameinput.rs:618` |
| 7 | `callbackToken` | `*mut u64` | `gameinput.rs:619` |

The fourth argument is `enumerationKind`, not `context`. Omitting it
shifts every later argument by one slot: `context` lands in
`callbackFunc`, and `callbackToken` receives the callback's code address.
The token write `*token = 1` then writes to code and faults with
0xC0000005 (historical Run 470 evidence on `research/483-pso-gap`; not in
the master evidence file).
That is why the signature must keep all seven arguments even though this
provider ignores the input, status and enumeration filters. No unit test
calls slot 9; the live Run 470 crash and its fix pin the shape, and the
vtable initializer keeps it at slot 9 (`gameinput.rs:651`).

## Scripted device (`RIPTIDE_VINPUT`)

**The gate is off by default, and the device is enumerated only when
`RIPTIDE_VINPUT` is set.** `vinput()` reads the variable by presence
(`gameinput.rs:151-153`), and every virtual entry checks it:

| entry | with the gate unset | with the gate set | code |
|---|---|---|---|
| `GetCurrentReading` | log, `E_NOTIMPL` | the static reading | `gameinput.rs:531-555` |
| `GetNextReading` | log, `E_NOTIMPL` | the static reading | `gameinput.rs:556-581` |
| `GetPreviousReading` | log, `E_NOTIMPL` | the static reading | `gameinput.rs:582-599` |
| `RegisterDeviceCallback` | log, `E_NOTIMPL` | token 1, callback with the device | `gameinput.rs:611-637` |

`RegisterDeviceCallback` is the enumeration: it writes
`callbackToken = 1`, then calls the callback synchronously with
`(1, context, device, timestamp, DEVICE_CONNECTED, 0)`
(`gameinput.rs:625-636`). No other path hands a device to the title, so
with the variable unset the title sees the boot object only.

Timeline, measured from the first `elapsed_ms()` call
(`gameinput.rs:158-164`):

| elapsed | device | keys |
|---|---|---|
| 0 to 1999 ms | buttons 0 | 0 |
| 2000 to 2049 ms | Start (0x1) + A (0x4) | Enter (HID 0x28) + Space (HID 0x2C), count 2 |
| 2050 ms and later | Start + A | 0 |

`scripted_buttons` holds Start+A from 2000 ms so a slow poller still sees
the pad (`gameinput.rs:165-172`);
`the_scripted_pad_presses_start_and_a_after_two_seconds` pins 0 at 0 and
1999 ms and Start+A at 2000 and 600000 ms (`gameinput.rs:753-759`).
`scripted_keys` returns the two keys only inside [2000, 2050)
(`gameinput.rs:228-235`);
`the_scripted_keys_press_enter_and_space_after_two_seconds` pins the
50 ms window and the HID usages (`gameinput.rs:842-857`).

The reading is one static object (`reading_object`,
`gameinput.rs:339-373`); `GetCurrentReading`, `GetNextReading` and
`GetPreviousReading` all return it in this snapshot. `GetInputKind`
reports the kind the title last asked for, with the keyboard kind 0x10 as
the default (`gameinput.rs:176-179, 397-400`). `GetGamepadState` returns
1 and fills the 28-byte `GamepadState` (`gameinput.rs:237-246, 471-496`);
`the_virtual_reading_and_device_are_wired` pins the kind, the connected
status and a non-null info (`gameinput.rs:761-777`). `GetUiNavigationState`
returns 1 and writes 0 (`gameinput.rs:497-503`).

## Implementation shape

- `module()` exports `GameInputCreate` from `gameinput.dll`; the export
  has a claim (`gameinput.rs:691-699`).
- The entry object is a `#[repr(C)]` `Object { vtable }` over a static
  `[usize; 22]` table, built once in a `OnceLock` (`gameinput.rs:27-44,
  639-679`).
- The device and reading objects are the same shape over static tables
  (`gameinput.rs:264-267, 306-373`); the reading object is process
  lifetime.
- Unimplemented methods use the `missing_method!` macro and
  `note_missing`, which logs the first call per method with the caller and
  returns the macro's configured result, either a named failure or 0
  (`gameinput.rs:47-63, 97-137`).
- The multi-byte fields are written with `to_le_bytes`; pointers are
  written as `usize as u64` (`gameinput.rs:288-296`).

## Facts and the tests that pin them

The module has 11 tests (`gameinput.rs:701-879`). Each row names the test
that asserts the fact and the code it checks.

| fact | test | code |
|---|---|---|
| `IGameInputDevice` is 22 slots; `GetDeviceInfo` is slot 3; slot 21 is last | `the_vtables_have_the_reference_shapes` (`gameinput.rs:824-840`) | `gameinput.rs:264, 306-337` |
| `IGameInputReading` is 25 slots; `GetInputKind` 3, `GetGamepadState` 22, `GetUiNavigationState` 24 | `the_vtables_have_the_reference_shapes` (`gameinput.rs:832-840`) | `gameinput.rs:266, 339-373` |
| `GameInputDeviceInfo` is 320 bytes; `infoSize` 320; `supportedInput` 0x40010; pointers at 256, 272 and 296 are non-null | `the_device_info_and_callback_are_abi_safe` (`gameinput.rs:796-822`) | `gameinput.rs:292-296` |
| `displayName` is a 16-byte `GameInputString` whose `data` pointer is non-null | `the_device_info_and_callback_are_abi_safe` (`gameinput.rs:817-821`) | `gameinput.rs:284-291` |
| `GameInputKeyState` is 12 bytes; `scanCode` 0, `codePoint` 4, `virtualKey` 8, `isDeadKey` 9, tail 10-11 | `the_key_state_is_the_twelve_byte_reference_layout` (`gameinput.rs:859-878`) | `gameinput.rs:203-210` |
| key codes are USB HID usages (Enter 0x28, Space 0x2C, W 0x1A, A 0x04) | `the_scripted_keys_press_enter_and_space_after_two_seconds` (`gameinput.rs:854-856`) | `gameinput.rs:181-193` |
| `GamepadState` is 28 bytes | `the_device_info_and_callback_are_abi_safe` (`gameinput.rs:798`) | `gameinput.rs:237-246` |
| the callback is six arguments; `deliver_device` passes token, context, device, timestamp, connected, 0 | `the_device_info_and_callback_are_abi_safe` (`gameinput.rs:782-802`) | `gameinput.rs:257, 600-609` |
| Start+A from 2 s | `the_scripted_pad_presses_start_and_a_after_two_seconds` (`gameinput.rs:753-759`) | `gameinput.rs:165-172` |
| Enter+Space only in [2.00 s, 2.05 s) | `the_scripted_keys_press_enter_and_space_after_two_seconds` (`gameinput.rs:842-857`) | `gameinput.rs:228-235` |
| the reading returns the keyboard kind, the connected status and non-null info | `the_virtual_reading_and_device_are_wired` (`gameinput.rs:761-777`) | `gameinput.rs:397-400, 471-516` |
| the export has a claim | `the_export_has_a_claim` (`gameinput.rs:742-751`) | `gameinput.rs:691-699` |
| the seven-argument `RegisterDeviceCallback` keeps `enumerationKind` fourth | no unit test calls slot 9; Run 470 live evidence (historical, `research/483-pso-gap`; not in the master evidence file) | `gameinput.rs:611-620, 651` |
| `RIPTIDE_VINPUT` is off by default and the device is enumerated only when set | no unit test sets the variable; the gate is the code | `gameinput.rs:151-153, 531-637` |

## Verification

- `cargo test --locked -p riptide-loader hle::gameinput` at 39ab52f on
  2026-12-05: 11 passed, 0 failed, 0 ignored, 273 filtered out.
- The facts table names the test and the code line for each required ABI
  fact. The two rows marked "no unit test" are the known gaps: slot 9 and
  the env gate.

## Findings (Run 476, historical)

The Run 476 evidence is on the `research/483-pso-gap` branch, not in the
master evidence file; these findings are historical.

The 12-byte key state is observed at runtime: `scan=0x28 code=0xd vk=0xd`
for Enter, `scan=0x2c code=0x20 vk=0x20` for Space, `size=12`, and
`GetKeyCount` goes 0 to 2 at 2000 ms and back to 0 at 2050 ms.
The title consumes the keyboard reading (`GetKeyCount`/`GetKeyState`) and
never calls `GetGamepadState` or `GetUiNavigationState` in that run.
It reads the keys but does not advance to `Game State` in that run. This
contract documents the ABI and the gate as they are, and does not change
the timeline.

## Risk

- The seven-argument `RegisterDeviceCallback` has no unit test. A
  compile-time call with all seven arguments, or a test that registers
  and asserts the token, would close the gap; the live Run 470 crash is
  the current proof.
- The device table's slot 0 is `reading_query_interface`
  (`gameinput.rs:311`), so a `QueryInterface` for `IID_IGameInputReading`
  on the device returns the device pointer. No test exercises device
  `QueryInterface`; treat that path as unverified.
- The reading is one static object in this snapshot, so `GetSequence` is
  always 0 and `GetNextReading`/`GetPreviousReading` do not walk a stream.
  The branch tip adds the bounded 64-reading stream; the ABI facts here do
  not change with it.
- The gate is presence-based, not `=1`; the code checks whether
  `RIPTIDE_VINPUT` exists, not its value. Keep it unset for the stable
  baseline.

## References

- `crates/riptide-loader/src/hle/gameinput.rs` at 39ab52f (the provider).
- `docs/evidence/2026-12-03/2026-12-03-present-target-instruments.md`
  (Runs 470 and 476: the callback shift and the 12-byte key state). The
  master copy ends at Run 142; those runs are historical and are on the
  `research/483-pso-gap` branch.
- `docs/decisions/0009-input-object-boot-instrument.md` (the boot
  instrument).
- `docs/plans/xuser-provider.md` on `research/483-pso-gap` (the plan
  shape, not the content).
