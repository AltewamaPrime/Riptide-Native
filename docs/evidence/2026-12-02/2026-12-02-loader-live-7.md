# Live loader run 7: the assert is a title heap struct, not our object

- Date: 2026-12-02
- Mode: entry (one instance, 120 s bound, lock created new and released in `finally`)
- Cache: `C:\Users\Nix\AppData\Local\Temp\opencode\riptide-live-7`
- Runner: `sha256=87AA1D8FA11A1A29CA5B62CC1A9AF2A9510B971ADA18A659C0F7D397BE875229`

## First failure

```text
BREAKPOINT rip=0x7ff8cbdd7178 game_scarlett_master.exe+0x2237178
BREAKPOINT rsi=0xd01539b00 owner=private/heap
```

Same title assert as run 6, now with context. The VEH logs before the title's own
handler and passes the exception on unchanged.

## The four answers

### 1. Is `rsi` ours or the title's?

`owner=private/heap`. It is not:

- a `GameInput` object or its vtable (ADR 0009),
- a `DStorage` factory or its vtable (ADR 0010),
- an HLE pseudo handle,
- inside a mapped image.

It is a private heap allocation in the title's address space.

### 2. First 0x40 bytes at `rsi`

```text
rsi+0x00: 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
rsi+0x10: 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
rsi+0x20: 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00
rsi+0x30: 60 1b 00 00 00 00 00 00 00 00 00 00 00 00 00 00
rsi+0xc=0x0 ZERO
[rsi]=0x0 vtable_owner=None
```

The struct is 0x28 bytes: the allocation at `0x2236d85` asks for `0x28` bytes and the
constructor `0x582a610` zeroes 0x28 bytes. `+0x30 = 0x1b60` is outside the allocation
(the next heap block), not a field. There is no vtable pointer at `+0`, and `+0xc` is
zero.

### 3. Caller frames

```text
frame 0  0x7ff752ca2716        (exception dispatch)
frame 1  0x7ff97f6d6df6        (exception dispatch)
frame 2  0x7ff97f6d6595        (exception dispatch)
frame 3  0x7ff97f77a47e        (exception dispatch)
frame 4  0x7ff8cbdd7178  game_scarlett_master.exe+0x2237178  int3
frame 5  0x7ff8cbdd6dae  game_scarlett_master.exe+0x2236dae
frame 6  0x7ff8cbde0eab  game_scarlett_master.exe+0x2240eab
frame 7  0x7ff8ca3bb253  game_scarlett_master.exe+0x81b253
frame 8  0x7ff8cef8c04f  game_scarlett_master.exe+0x53ec04f
frame 9  0x7ff8cef8bf3a  game_scarlett_master.exe+0x53ebf3a
frame 10 0x7ff8c9c061f0  game_scarlett_master.exe+0x661f0
frame 11 0x7ff8cb8b09c9  game_scarlett_master.exe+0x1d109c9
```

### 4. Which HLE return is at the creation site?

**None.** The object is created by the title:

```text
0x2236d85: mov  ecx, 0x28        ; size
0x2236d8a: mov  edx, 8           ; alignment
0x2236d8f: call 0x4d9c160        ; title allocator
0x2236d94: mov  rcx, rax
0x2236d97: mov  rsi, rax
0x2236d9a: call 0x582a610        ; zeroes 0x28 bytes
0x2236da2: mov  [0x7453e58], rsi
0x2236da9: call 0x2236e00
```

`0x2236e00` performs a table lookup at `0x56eb10`. On failure it jumps to the check:

```text
0x2236e6e: call 0x56eb10
0x2236e73: test al, al
0x2236e75: je   0x223716c
...
0x223716c: mov  ecx, [rsi + 0xc]
0x223716f: call 0x6170           ; test ecx, ecx
0x2237178: int3                  ; when zero
```

The lookup walks a table whose count is at `[rcx+0xc04]` and whose entries are 0x100
bytes (`0x56eb30`). The failure leaves the 0x28-byte result struct zero. The field at
`+0xc` is an **output of that lookup**, not one of our objects and not a value we set.

## What this means

- The assert is a title-side lookup miss, not a missing import, storage method or COM
  object.
- Setting `+0xc` to a non-zero value would bypass a check whose consumer is still
  unknown. It is not done.
- The next work is to identify the table and key used by `0x56eb10` / `0x643cd0` and
  why the lookup misses (a missing file/path, an early-returned object, or a state we
  failed to fill). That is offline analysis before another run.

## QAPI hypothesis: tested and rejected

The leading hypothesis was that `[rcx+0xc04]` is the count of runtime areas we
registered, so a declined `QueryApiImpl` left the lookup empty. The code does not fit:

- `0x643cd0` is a **thread-local getter**: `gs:[0x58]` → TLS block → `+0x7f0`. It is
  not a QAPI area registry.
- `0x643d60` creates the thread-local object (0xc10 bytes) and initializes
  `[+0xc00] = 0x1_00000000` (one-entry capacity, zero used), `[+0xc08] = 0`,
  `[+0xc0c] = 0`. The table is a **path cache**, not a GUID table.
- `0x643c90` tests a string for `/`, `\` or `:` — a path predicate.
- `0x968480` parses drive/UNC prefixes and compares hashes
  `0xb37535d9`, `0x46b0fb26`, `0x5dccb711` and string prefixes; it resolves a
  filesystem root.
- The key at `0x678d1bb` contains UTF-16 `D:\LocalDumps` and `D:/LocalDumps`.
- The five QAPI GUIDs live at `0x5f41040`…`0x5f41180`; none is passed to `0x56eb10`.

So the lookup is a **virtual path/mount resolver**, and the key is a path. The direct
QAPI hypothesis is false. It remains possible that a runtime area populates the mount
table, but the code does not show that; the next step is to identify what registers a
path root and why `D:\LocalDumps` is not resolved.

Host note: drive `D:` exists (8.9 GB free); `D:\LocalDumps` does not. The directory was
not created and `+0xc` was not faked. The dump directory may be a crash-handler
requirement rather than a game asset path; that has to be established from the mount
producer, not assumed.


## Parsed and bound

```text
runner sha256=87AA1D8FA11A1A29CA5B62CC1A9AF2A9510B971ADA18A659C0F7D397BE875229
mode: entry
parsed: base=0x7ff8c9ba0000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=23 host=470 title=72 missing=22
traps bound: 22
```

The five `MISSING-QAPI` pairs and `RegisterDeviceCallback` repeated and were tolerated;
no `MISSING-DSTORAGE` method was named.

## Launch integrity

The run was blocked briefly by an active `victory-rtcache` job (`m2c-sample`), then
launched as soon as the lock cleared. The launcher now tolerates cargo's stderr without
treating it as a terminating error; the build exit code is checked explicitly. Runner
hash in `runner-sha256.txt` and `loader-report.txt` matches the build.
