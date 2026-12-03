command: cargo test --locked -p riptide-verify --example audit_rootbind && cargo run --locked -q -p riptide-verify --example audit_rootbind -- crates/riptide-dxbc/tests/fixtures/cs_resources/cs_6_0.dxbc /tmp/rootbind-positive.txt
date: 2026-12-03
host: WSL/Linux; Rust 1.98.1; synthetic DXBC/PSV0 and root-signature fixtures; offline
result: 3 example tests pass. The pinned `cs_resources` fixture reports B7/S1/T3/T4/U2 covered; moving B7 to B8 reports `B7 space 1 missing` and `B8 space 1 extra` with exit 1. A container with no PSV0 is rejected by name.

# Offline root-bind coverage audit (#423)

`crates/riptide-verify/examples/audit_rootbind.rs` parses the container's PSV0 resource records and compares their t/u/b/s registers against a supplied `RootSignatureDesc`. The text rootbind format is `class space register [count]`; descriptor table ranges cover contiguous registers.

The example tests cover the required t0/u0/u1/b0 positive case, a moved b0->b1 negative case, and a no-PSV0 container. The CLI output for the pinned fixture is:

```text
B7 space 1 covered
S1 space 2 covered
T3 space 2 covered
T4 space 2 covered
U2 space 3 covered
exit=0
```

Negative root signature (B7 moved to B8):

```text
S1 space 2 covered
T3 space 2 covered
T4 space 2 covered
U2 space 3 covered
B7 space 1 missing
B8 space 1 extra
exit=1
```
