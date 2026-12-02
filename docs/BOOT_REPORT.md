# Boot report format

The first line is the **first failure**, not a summary. A report that starts with
"boot failed" is not actionable; the first failing import or instruction is.

## Bind failure

```text
FAIL bind <dll>!<symbol> [ordinal #N] [name <resolved-name>] -> <address-tried> \
     (<ours|host|title|stub>) : <reason>
```

- `<dll>` exactly as the import names it.
- `<symbol>` is the name or `#ordinal`; if an ordinal resolved, show the resolved name.
- `<address-tried>` is the address the resolver actually attempted (0 if it never got
  one); not the address it hoped for.
- Provenance is `ours` (HLE), `host`, `title` or `stub`.
- `<reason>` is the typed error: not exported, no name, wrong signature claim, host
  load failed, etc.

For an HLE route, the record also carries the signature claim:
`signature <function>(<arity>) <checked_by>`. A name without a claim is not an HLE
route.

## Entry fault

```text
ENTRY FAULT rip=0x<rip> <module>+0x<rva>
last imports bound:
  <dll>!<symbol> -> 0x<address> (<ours|host|title|stub>)
  ... five lines, most recent first
```

The module and RVA come from the crash reporter, not from arithmetic on a guessed
base. The five imports are the last five `BindRecord`s before entry; if fewer than
five, list what exists.

## Stub call

A deliberate stub names the caller, not just the callee:

```text
FAIL call <dll>!<symbol> from <caller-module>+0x<rva> -> <return> : <reason>
```

`WS2_32!accept` is the first such stub: it returns `INVALID_SOCKET` with
`WSAENETUNREACH` and names the caller's module+RVA. If the first line of a boot report
is `accept`, that is a **result about the title** (a middleware telemetry path, for
example), not a bug in the loader.

## When nothing fails

```text
OK <stage> ...
```

Then the three sections, in this order:

1. **parsed** — machine, base, entry, sections, imports/symbols, exports, TLS,
   relocations/exception/load config.
2. **bound** — counts by provenance, then the per-module list; for HLE rows, the
   signature claim.
3. **failed** — every failure with the fields above; `(none)` if empty.

The first line is always the first failure when there is one. Do not put a summary
above it.

## Current report

The parse report (`docs/evidence/2026-12-02/2026-12-02-loader-report-0.md`) is a
parse-only artifact and starts with a class summary because no bind was attempted.
The first live boot report follows this file, failure first.
