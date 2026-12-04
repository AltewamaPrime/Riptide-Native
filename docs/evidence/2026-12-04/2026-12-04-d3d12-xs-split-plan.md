command: cargo test --color never -p riptide-loader
date: 2026-12-04
host: Windows; PowerShell 7.6.2; Rust 1.98.1; no GPU; no title
result: The d3d12_xs.rs split plan maps all 709 top-level items to a destination module, pins the 15,667-line base file and the 232/88 test counts, and leaves source and tests untouched; fmt, clippy, the loader suite and the evidence index pass.
title: d3d12_xs.rs mechanical split plan (#453, claim #713)

# d3d12_xs.rs mechanical split plan (#453, claim #713)

## Scope

This is the plan-and-evidence slice of claim #713. It adds:

- `docs/plans/d3d12-xs-split.md` (new)
- `docs/evidence/2026-12-04/2026-12-04-d3d12-xs-split-plan.md` (new)
- `docs/evidence/INDEX.md` (regenerated)

It changes no source and no test. The implementation is a later slice under the
same claim. The split is mechanical: no behaviour, vtable, ABI or host-call-order
change is allowed.

## Base

`upstream/master` was fetched on 2026-12-04. It had advanced from the task's
`d51c0fd` to:

```text
617ae77005fbf93c65525600e88f381eb0febb83 2026-12-04 05:23:41 +0000 docs: refresh README dashboard and progress
```

`617ae77` contains `d51c0fd`; the branch was cut from the fetched head. The
issue's 14,416-line figure is stale. The measured file is 15,667 lines.

## Inventory

The file was measured, not estimated:

```powershell
$f = 'crates/riptide-loader/src/hle/d3d12_xs.rs'
(Get-Item $f).Length
[System.IO.File]::ReadAllLines((Resolve-Path $f)).Count
git hash-object $f
(Get-FileHash $f -Algorithm SHA256).Hash.ToLower()
```

Output:

```text
572932
15667
7d04227fcfbda097e5e34043120f91f1ff2ff0b6
45bb6baa5cd3e3faa59c20c6fd424f5727454e3bdb03a8a7ce4541e5304dd1e1
```

The top-level inventory was built with a temporary Rust program using
`syn` 2.0.119 and `proc-macro2` 1.0.107. It parses the file and prints every
`syn::Item` with three line coordinates: attribute start, item end, and the
declaration keyword line. The source is in Appendix A. The command:

```powershell
syn-inventory.exe crates/riptide-loader/src/hle/d3d12_xs.rs
```

Output totals:

| Kind | Count |
| --- | --- |
| `fn` | 182 |
| `extern "system" fn` | 143 |
| `const` | 98 |
| `static` | 86 |
| `struct` | 81 |
| `type` | 66 |
| `impl` | 17 |
| `macro` | 14 |
| `use` | 14 |
| `unsafe fn` | 4 |
| `mod` | 3 |
| `enum` | 1 |
| **Total** | **709** |

The compiled inventory output was 709 rows. Its capture-file hash is not
used as a gate because it varies with encoding and line endings; the exact row
set is reproduced in Appendix A of the plan.

The item-to-module mapping was generated from that output and is reproduced
as Appendix A of the plan. Mapping totals, with item counts and the sum of
item spans (attribute line through last line; blank lines and section comments
are not included):

| Destination | Items | Item-span lines |
| --- | --- | --- |
| `device.rs` | 154 | 2,614 |
| `list.rs` | 125 | 2,128 |
| `queue.rs` | 117 | 2,163 |
| `resource.rs` | 106 | 1,956 |
| `view.rs` | 95 | 2,031 |
| `common.rs` | 52 | 405 |
| `diagnostics.rs` | 36 | 390 |
| `facade` | 22 | 350 |
| `tests.rs` | 1 module | 2,456 |
| `allocator_callback_tests.rs` | 1 module | 609 |
| **Total** | **709** | |

No item is unassigned. The grouped plan appendix (303 lines) has SHA-256
`75b01521db5ebd1065316344d9aadb8b0d0a0ceebdefc089f062e47d1a41db79`; it can
be re-hashed from the committed plan.

The plan's section table uses the same base coordinates. The full per-item
table is the authoritative inventory; the section table is only a reading
aid.

## Test baseline

The loader library has 232 tests. The `hle::d3d12_xs` filter has 88: 73 in
`tests` and 15 in `allocator_callback_tests`.

```powershell
cargo test --color never -p riptide-loader --lib -- --list |
  Where-Object { $_ -match ': test$' } |
  Set-Content -Encoding utf8 all-lib-tests.txt
(Get-Content all-lib-tests.txt).Count
(Get-Content all-lib-tests.txt | Select-String 'd3d12_xs').Count
(Get-FileHash all-lib-tests.txt -Algorithm SHA256).Hash.ToLower()
```

Output:

```text
232
88
96f182bd5d09daa6509f440f4ff185d7319fc07209e19f6617eec92256b7df2f
```

The full loader suite:

```powershell
cargo test --color never -p riptide-loader
```

Filtered output:

```text
running 232 tests
test result: ok. 232 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
running 3 tests
test result: ok. 3 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
running 1 test
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
running 0 tests
test result: ok. 0 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out
```

That is 236 tests across targets: 232 lib, 3 `static_tls`, 1 `examples/run`,
0 doc-tests.

## Gates

```powershell
cargo fmt --all -- --check
```

Exit 0, no output.

```powershell
cargo clippy --color never -p riptide-loader --all-targets -- -D warnings
```

Exit 0. Final line: `Finished dev profile [unoptimized + debuginfo] target(s)`.

```powershell
pwsh -NoProfile -File tools/evidence-index.ps1
pwsh -NoProfile -File tools/evidence-index.ps1 -Check -Strict
```

Output after regenerating the index:

```text
wrote docs/evidence/INDEX.md (265 entries; 0 missing dates)
docs/evidence/INDEX.md is up to date
```

The entry count includes this evidence file. The strict check validates the
INDEX links and every relative link inside every evidence entry.

## Call-order harness status

No call-order baseline was captured in this slice because the slice changes no
source or test, and the plan's Slice 0 is the first place the trace is added.
The plan identifies the harness and the exact command:

- Harness: the two in-file test modules, `hle::d3d12_xs::tests` and
  `hle::d3d12_xs::allocator_callback_tests`, with 26 test host callbacks:
  25 non-unsafe shims plus the unsafe DXGI output callback `host_get`.
  `call_queue_slot` is a naked trampoline, not a host callback, and is
  excluded.
- Trace: one `fake_call("<label>")` at each of the 26 host callbacks,
  enabled by `RIPTIDE_FAKE_CALL_TRACE=1`.
- Command:
  `cargo test --color never -p riptide-loader --lib hle::d3d12_xs -- --test-threads=1 --nocapture`.
- Comparison: `git diff --no-index --unified=0 before.trace after.trace` must
  be empty.

This slice does not claim that a trace was run. It claims the harness and
command are specified and that the plan stages the trace before the first
production move.

## Post-commit scope check

After the commit, the branch has one commit on `upstream/master` and only the
three planned files:

```powershell
git diff --stat upstream/master...HEAD
git status --short --branch
pwsh -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

Output:

```text
 .../2026-12-04/2026-12-04-d3d12-xs-split-plan.md   |  359 ++++++
 docs/evidence/INDEX.md                             |    1 +
 docs/plans/d3d12-xs-split.md                       | 1158 ++++++++++++++++++++
 3 files changed, 1518 insertions(+)
## plan/453-d3d12-xs-split
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

`origin/master` in this fork is older than the upstream base (`fbb09cf`), so
the local `-Changed origin/master` check sees legacy entries. The CI checkout
uses the upstream base as `origin/master`; the equivalent local check against
`upstream/master` is the one above.

## Verification checklist

- [x] File size, line count, blob and SHA-256 measured.
- [x] 709 top-level items counted and all assigned to a destination.
- [x] 232 loader lib tests and 88 `d3d12_xs` tests counted; test-name hash recorded.
- [x] 236 tests pass across loader targets.
- [x] `cargo fmt --all -- --check` passes.
- [x] `cargo clippy -p riptide-loader --all-targets -- -D warnings` passes.
- [x] `docs/evidence/INDEX.md` regenerated; `-Check -Strict` passes.
- [x] `git diff --stat upstream/master...HEAD` shows only the three planned files.
- [x] No source or test file changed.
- [ ] Call-order baseline: Slice 0 of the implementation.
- [ ] CI: runs after the branch is pushed and the PR is opened.

## Limitations

- The inventory tool is a temporary `syn` program, not a repository tool. Its
  source and dependency versions are in Appendix A so the 709 rows can be
  reproduced. The plan's Appendix A is the checked-in result.
- The line numbers are base-commit coordinates. After the first production
  move they are historical; the implementation must regenerate the inventory
  rather than editing the old ranges.
- The call-order harness uses the test-only host callbacks. It cannot see a
  host call that bypasses the 26 callbacks; Slice 0 counts all 27 extern
  functions, subtracts the one naked trampoline, and requires 26, so a new path
  fails the gate.
- No GPU, title or game data is involved.

## Appendix A: inventory tool source

`Cargo.toml`:

```toml
[package]
name = "syn-inventory"
version = "0.1.0"
edition = "2021"

[dependencies]
syn = { version = "2", features = ["full", "printing", "extra-traits"] }
proc-macro2 = { version = "1", features = ["span-locations"] }
quote = "1"
```

`src/main.rs`:

```rust
use proc_macro2::Span;
use quote::ToTokens;
use syn::spanned::Spanned;

fn item_name(item: &syn::Item) -> (String, String) {
    match item {
        syn::Item::Const(i) => ("const".into(), i.ident.to_string()),
        syn::Item::Enum(i) => ("enum".into(), i.ident.to_string()),
        syn::Item::ExternCrate(i) => ("extern-crate".into(), i.ident.to_string()),
        syn::Item::Fn(i) => {
            let kind = if i.sig.abi.is_some() {
                "extern-fn"
            } else if i.sig.unsafety.is_some() {
                "unsafe-fn"
            } else {
                "fn"
            };
            (kind.into(), i.sig.ident.to_string())
        }
        syn::Item::ForeignMod(_) => ("foreign-mod".into(), String::new()),
        syn::Item::Impl(i) => ("impl".into(), i.self_ty.to_token_stream().to_string()),
        syn::Item::Macro(i) => (
            "macro".into(),
            i.ident
                .as_ref()
                .map(|id| id.to_string())
                .unwrap_or_else(|| "macro_rules".into()),
        ),
        syn::Item::Mod(i) => ("mod".into(), i.ident.to_string()),
        syn::Item::Static(i) => ("static".into(), i.ident.to_string()),
        syn::Item::Struct(i) => ("struct".into(), i.ident.to_string()),
        syn::Item::Trait(i) => ("trait".into(), i.ident.to_string()),
        syn::Item::TraitAlias(i) => ("trait-alias".into(), i.ident.to_string()),
        syn::Item::Type(i) => ("type".into(), i.ident.to_string()),
        syn::Item::Union(i) => ("union".into(), i.ident.to_string()),
        syn::Item::Use(i) => ("use".into(), i.tree.to_token_stream().to_string()),
        _ => ("other".into(), String::new()),
    }
}

fn decl_span(item: &syn::Item) -> Span {
    match item {
        syn::Item::Const(i) => i.const_token.span,
        syn::Item::Enum(i) => i.enum_token.span,
        syn::Item::ExternCrate(i) => i.extern_token.span,
        syn::Item::Fn(i) => i.sig.span(),
        syn::Item::ForeignMod(i) => i.abi.span(),
        syn::Item::Impl(i) => i.impl_token.span,
        syn::Item::Macro(i) => i.mac.path.span(),
        syn::Item::Mod(i) => i.mod_token.span,
        syn::Item::Static(i) => i.static_token.span,
        syn::Item::Struct(i) => i.struct_token.span,
        syn::Item::Trait(i) => i.trait_token.span,
        syn::Item::TraitAlias(i) => i.trait_token.span,
        syn::Item::Type(i) => i.type_token.span,
        syn::Item::Union(i) => i.union_token.span,
        syn::Item::Use(i) => i.use_token.span,
        _ => item.span(),
    }
}

fn main() {
    let path = std::env::args().nth(1).expect("usage: syn-inventory <file.rs>");
    let src = std::fs::read_to_string(&path).expect("read source");
    let file = syn::parse_file(&src).expect("parse rust source");
    for item in &file.items {
        let span = item.span();
        let (kind, name) = item_name(item);
        println!(
            "{}\t{}\t{}\t{}\t{}",
            span.start().line,
            span.end().line,
            decl_span(item).start().line,
            kind,
            name
        );
    }
}
```
