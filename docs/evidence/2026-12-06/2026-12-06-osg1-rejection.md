command: tools/dxil-validate.ps1 <run-507-container.dxbc>
date: 2026-12-06
host: Windows 11 x64, NVIDIA GeForce RTX 5070, D3D12 (repository host; Run 507's own host line is not on this tree: UNVERIFIED)
result: rejected by the validator: Container part Program Output Signature does not match expected for module
title: OSG1 rejection: name and semantic index are separate fields (#1022)

# OSG1 rejection: name and semantic index are separate fields (#1022)

This is the worked example for [Failed or reverted attempts](../README.md#failed-or-reverted-attempts).
It records Run 507's OSG1 rejection; it is not a new run. Facts are cited where
they exist, and values this tree does not establish are marked **UNVERIFIED**.

## What was tried

Run 507 built the pixel shader's output signature into an `OSG1` part and passed
the container to the validator. The run tested 192 variants of the signature row
before it found the accepted form (#1022, #1025). The exact 192 variant values
and the container path are not on this tree: **UNVERIFIED**.

The writer's accepted form is in `crates/riptide-shader/src/emit/container.rs`:

- `SigElement` carries `name: String` and `index: u32` as separate fields
  (`:8-10`).
- The 32-byte row writes stream, name offset, `index`, system value, component
  type, register, mask and `rw` in that order (`:98-108`).
- The names block holds the bare semantic name; the row's name offset points
  into that block (`:111-114`).
- The tests from #1018 pin the layout: a `SV_Target` row keeps `index = 4` in
  the row and its name in the names block (`:534-660`, commit `1829171`).

The console-side parser keeps the same two fields apart: `name` is the
NUL-terminated string and `index` is the word at `+8`
(`crates/riptide-shader/src/emit/mod.rs:1681-1692,1756-1758`).

## The measurement

The validator rejected the part with:

```text
Container part Program Output Signature does not match expected for module
```

That message is quoted by #1013 and #1019. The exact Run 507 command line is
not recorded on this tree: **UNVERIFIED**. The rejecting tool in the repository
is `tools/dxil-validate.ps1`, which stages the pinned DXC archive and runs
`dxv.exe` on a copy of the container (`tools/dxil-validate.ps1:55-75`). Use it
as:

```text
tools/dxil-validate.ps1 <container.dxbc>
```

## What was learned

The field that mattered was the semantic index. The writer was right: it
already wrote a bare semantic name and a separate `index` word. The caller had
embedded the index in the name (for example `SV_Target0` instead of
`SV_Target` plus `index = 0`), so the name in the `OSG1` did not match the name
the module expected. The exact caller string from Run 507 is **UNVERIFIED**;
the distinction itself is pinned by `container.rs:8-10,98-114` and the tests
above.

The failing class is name/index conflation. The accepted class is one bare
semantic name plus one index field per row, the shape the writer already used.

## What would make it succeed

Pass the bare semantic name and its index as separate values. No writer change
is missing: the writer accepts both fields today, and #1018 pins that layout.
Run 507 needed the caller's correct name/index pair, not a new instruction.

## Correction rule

This entry is append-only like the journal. When a later run contradicts it,
append a new dated entry or a correction section that cites this entry; do not
rewrite the old measurement. See
[CONTRIBUTING.md](../../../CONTRIBUTING.md#evidence-discipline).

## Sources

- [#1022](https://github.com/Nixitov/Riptide-Native/issues/1022), 2026-12-06:
  Run 507, 192 row variants, and the conclusion that the writer was right and
  the caller embedded the index in the name.
- [#1025](https://github.com/Nixitov/Riptide-Native/issues/1025), 2026-12-06:
  the claim record for the same scope and facts.
- [#1013](https://github.com/Nixitov/Riptide-Native/issues/1013), 2026-12-06:
  the validator message and the 32-byte row fields.
- [#1019](https://github.com/Nixitov/Riptide-Native/issues/1019), 2026-12-06:
  the `OSG1` rejection and the row fields.
- [#1018](https://github.com/Nixitov/Riptide-Native/pull/1018) and commit
  `1829171`: tests pin the row layout and name/index split.
- `crates/riptide-shader/src/emit/container.rs:8-10,98-114,534-660`.
- `crates/riptide-shader/src/emit/mod.rs:1681-1692,1756-1758`.
