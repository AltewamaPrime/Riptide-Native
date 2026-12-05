command: cargo test -p riptide-verify
date: 2026-12-04
host: Windows 11 Pro 10.0.26200 x64; Rust 1.98.1 MSVC; DXC 1.8.2502.11 for the manual library cross-check; no GPU or game data used
result: 5 entry-point tests and the full riptide-verify crate pass; missing and malformed entries return EntryPointMissing, DXC library global entries verify, and modules without !dx.entryPoints still verify
title: Named DXIL entry points must resolve (#832, claim #839)

# Named DXIL entry points must resolve (#832, claim #839)

`read_program` collected `!dx.entryPoints` names with `filter_map`, so a node
without a readable name vanished and a name was never compared with the
module's functions. A writer module could define only `main`, declare
`!dx.entryPoints = "missing"`, and still verify.

## Change

`DiagnosticKind::EntryPointMissing` is new. For every id in a present
`!dx.entryPoints` list:

- DXC's library global entry `!{null, !""}` is skipped for `lib` modules: it
  has no function operand and an empty name;
- an id that is not a metadata node, or a node without a readable non-empty
  name at operand 1, produces `EntryPointMissing` with the entry index;
- a null function operand with a non-empty name produces `EntryPointMissing`;
- operand 0 must be a metadata value that resolves to a non-declaration
  function in `module.functions`;
- the name must also match a non-declaration function name.

The names collected for `ModuleSummary` are readable names from accepted
entries. Modules without `!dx.entryPoints` take the same empty-list path as
before, so the minimal writer fixture at
`crates/riptide-verify/tests/verify.rs:52-77` that deliberately omits the
metadata still verifies. Library modules that carry DXC's global entry also
verify, so a real `lib_6_3` container is not rejected for lacking a function on
that entry. Container parsing, PSV0 checks, checksum handling and the DXIL
writer are unchanged.

## Tests

`requires_a_named_entry_point_to_resolve_to_a_defined_function` builds a writer
module that defines `main`. Naming `main` verifies and reports
`entry_points == ["main"]`. Naming `missing` returns one
`EntryPointMissing` whose message contains `missing` and `entry 0`; the
`riptide-verify` binary exits 1 with stderr starting `EntryPointMissing: `.

`requires_the_entry_function_operand_to_resolve` covers a node with a null
function operand and the name `main`, which now returns `EntryPointMissing`
even though a defined `main` exists. It also covers a node whose function
operand resolves to a declaration rather than a definition, which returns
`EntryPointMissing` and names `ghost`.

`names_an_entry_point_node_without_a_readable_name` builds an entry node with a
function operand but no name operand. It returns one `EntryPointMissing` that
names `entry 0` instead of panicking or silently dropping the entry.

`accepts_the_dxc_library_global_entry` builds a `lib` module with the global
entry `!{null, !""}`. It verifies with an empty `entry_points` list. Adding
`!{@main, !"main"}` after it verifies with `entry_points == ["main"]`. Adding
`!{@main, !"missing"}` after it returns exactly one `EntryPointMissing` naming
`entry 1`, which proves the index and the library skip together. The same global
entry in a compute module returns one `EntryPointMissing` naming `entry 0`, so
the exemption is limited to `lib`.

`accepts_a_module_without_entry_point_metadata` builds the same module with no
`!dx.entryPoints` named metadata. It verifies and reports an empty
`entry_points` list. The pre-existing
`reports_console_calls_and_unused_declarations` also builds a module without
the metadata and still passes, as do the PSV0 and checksum tests.

## Commands and output

Focused entry-point tests:

```powershell
cargo test -p riptide-verify --test verify entry -- --nocapture
```

```text
running 5 tests
test names_an_entry_point_node_without_a_readable_name ... ok
test accepts_a_module_without_entry_point_metadata ... ok
test requires_the_entry_function_operand_to_resolve ... ok
test accepts_the_dxc_library_global_entry ... ok
test requires_a_named_entry_point_to_resolve_to_a_defined_function ... ok

test result: ok. 5 passed; 0 failed; 0 ignored; 0 measured; 23 filtered out; finished in 0.06s
```

Full crate tests:

```powershell
cargo test -p riptide-verify --color never
```

```text
tests\verify.rs: 27 passed; 0 failed; 1 ignored; 0 measured; 0 filtered out
examples\audit_rootbind.rs: 8 passed; 0 failed; 0 ignored
examples\verify_pack.rs: 8 passed; 0 failed; 0 ignored
Doc-tests riptide_verify: 0 passed; 0 failed
```

The one ignored test is `write_dxv_inputs`, which writes files for an external
validator cross-check.

Formatting:

```powershell
cargo fmt --all -- --check
```

Exited 0 with no output.

Clippy:

```powershell
cargo clippy -p riptide-verify --all-targets -- -D warnings
```

```text
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.49s
```

## Real DXC library cross-check

DXC 1.8.2502.11 produced an empty `lib_6_3` library and a library with a compute
and a pixel entry. The empty library carries only the global entry
`!{null, !""}`. The two-entry library adds `!{@cs1, !"cs1"}` and
`!{@ps1, !"ps1"}`.

`empty.hlsl`:

```hlsl
float helper(float x) { return x; }
```

`twoshader.hlsl`:

```hlsl
[shader("compute")]
[numthreads(1,1,1)]
void cs1(uint3 id : SV_DispatchThreadID) { }

[shader("pixel")]
float4 ps1() : SV_Target { return 1; }
```

Compile and verify:

```powershell
$dir = Join-Path $env:TEMP 'rt-entrypoint-lib'
& 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe' -T lib_6_3 -Fo "$dir\empty.dxbc" "$dir\empty.hlsl"
& 'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe' -T lib_6_3 -Fo "$dir\twoshader.dxbc" "$dir\twoshader.hlsl"
cargo run -q -p riptide-verify -- "$dir\empty.dxbc"
cargo run -q -p riptide-verify -- "$dir\twoshader.dxbc"
```

Key output lines, both exit 0:

```text
empty: ok: 1828 B, 6 parts, dxil-ms-dx, lib 6.3
twoshader: !dx.entryPoints: cs1, ps1
twoshader: ok: 2636 B, 6 parts, dxil-ms-dx, lib 6.3
```

## Limits

The check requires the function operand to resolve to a defined function and
the name to match a defined function, but it does not require those two to be
the same function. It does not validate signatures, resources or properties
inside the entry node.
