# 0008: Dynamic console dependencies are part of the ABI

- Status: accepted
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Supersedes: -
- Related: ADR 0001 (reuse/rewrite), ADR 0005 (console HLE), ADR 0006 (import
  resolution)

## Context

The static import census of the title says 68 DLLs and 587 symbols. It is accurate and
it is **not the whole requirement**.

Live run 2 (`docs/evidence/2026-12-02/2026-12-02-loader-live-2.md`) got past
`D3D12ConfigureVirtualMemoryX`, then asserted at title RVA `0x5a91c21`. The call path
leads to `LoadLibraryExW("xgameruntime.dll")`. That DLL is not in the import table. The
host does not have it, the load returned null, and the title turned that into
`0x89240101` and `STATUS_BREAKPOINT`.

Live run 3 (`docs/evidence/2026-12-02/2026-12-02-loader-live-3.md`) answered the load
with a pseudo handle. The title then resolved six exports in one block:

```text
QueryApiImpl
InitializeApiImpl
InitializeApiImplEx
InitializeApiImplEx2
XErrorReport
UninitializeApiImpl
```

All six returned null because the pseudo module had no exports; the same assert fired.
The resolution is one block, not a retry: the title's runtime stub populates a function
table before initialisation.

## Decision

### 1. The census is a lower bound

A GDK title's dependency surface is:

```text
static imports
+ LoadLibraryExW/A / LoadLibraryW/A of console DLLs
+ GetProcAddress lookups inside them
```

No static census can see the second and third rows. A future report must not say "all
imports are bound, therefore the loader is complete."

### 2. Console DLL loads are answered by the loader, not the host

`LoadLibraryExW/A` and `LoadLibraryW/A` are HLE exports. A name that one of our HLE
modules serves gets a **pseudo handle**; a title image gets its mapped base; everything
else goes to the host loader unchanged.

### 3. The pseudo handle is stable and cannot collide

The handle is the address of a one-byte leaked `Box<u8>` in our own process, recorded
in two maps at once:

- `by_name: HashMap<String, usize>` (normalised `name.dll`) gives the **same** handle
  on every call;
- `by_handle: HashMap<usize, String>` lets `GetProcAddress`, `GetModuleHandle` and
  `FreeLibrary` recognise it.

It is never freed, so it cannot be reused. It is outside every mapped image and every
title allocation, so it cannot collide with a real module base. `GetModuleHandleW/A`
returns that same handle for the module name, loaded or not; `FreeLibrary` returns 1
and keeps it loaded.

### 4. A missing dynamic export is a named null, not a success stub

`GetProcAddress` on a pseudo handle resolves the HLE export if it exists. Otherwise it
logs

```text
MISSING-EXPORT <dll>!<name> from <module>+0x<rva> -> null
```

once per `(dll, name)` and returns null. Null is the correct failure shape for a lookup:
the title decides whether the export is optional, and the log names the requirement
either way. A non-null stub would let the title call code that does not exist and move
the failure away from the name.

### 5. Initialisation is real; unimplemented areas fail by name

The six `xgameruntime.dll` initialisation exports are implemented with the translator's
behaviour: the three initialisers return `S_OK`, `UninitializeApiImpl` is a no-op, and
`XErrorReport` logs. `QueryApiImpl` has no areas yet; it clears the out pointer, logs

```text
MISSING-QAPI provider=<guid> iid=<guid> from <module>+0x<rva> -> NOT_SUPPORTED
```

once per pair, and returns `HRESULT_FROM_WIN32(ERROR_NOT_SUPPORTED)`. The first runtime
area the title asks for is therefore the next named piece, instead of an unexplained
assert.

### 6. Instruments stay instruments

A pseudo handle, a null export, a `MISSING-EXPORT` line and a `MISSING-QAPI` line are
not implementations. The loader report counts them separately (`traps bound`) and the
missing-import table does not shrink when one answers.

## Consequences

- Each live run names the next dynamic export or runtime area; implement in that order.
- `GetModuleHandleW` for a console DLL always returns the same non-image handle.
- Title images stay loaded; `FreeLibrary` does not unload them.
- The classification table is about static imports only. Dynamic names live in the
  live reports until they become exports of an HLE module.

## Evidence

- `docs/evidence/2026-12-02/2026-12-02-loader-live-2.md` (load failure, decoded assert).
- `docs/evidence/2026-12-02/2026-12-02-loader-live-3.md` (six exports, one block).
- `crates/riptide-loader/src/hle/kernel.rs` (pseudo handles, lookup policy).
- `crates/riptide-loader/src/hle/xgameruntime.rs` (six initialisation exports).
- Reference: `victory-hle/src/modules/kernel.rs:107-178, 302-330`;
  `victory-hle/src/modules/xgameruntime.rs:193-286`.
