command: cargo test -p riptide-dump --quiet ; cargo run --release -p riptide-dump --example verify -- C:\Users\Nix\Desktop\VIctory-research\dumps\2026-12-02
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, rustc 1.98.1, PowerShell 5.1.26100.9818
result: the page directory round-trips 36,025/36,025 entries, the three known headers match, and the independent 64-byte scan reproduces the gate report exactly: 2,682 headers, 4/251/1,395/762/270 by marks.

```text
== cargo test -p riptide-dump ==

running 15 tests
...............
test result: ok. 15 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s


running 1 test
.
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s


running 1 test
.
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.00s

all doctests ran in 0.25s; merged doctests compilation took 0.20s

== verify against the capture ==
dump: C:\Users\Nix\Desktop\VIctory-research\dumps\2026-12-02
arenas: 37
page entries: 36025
lines: pages=36025 built=8712 packed=1772 walked=4 frame=1 other=0
page entries round-tripped: 36025
known 0xcc7b80100 -> arena 3 + 0x1030100: v6 marks=0x8002 nodes=351 elements=192 element_offset=0x300 box_offset=0x3300 root=0xaec
known 0xdb4fa0000 -> arena 0 + 0x0: v6 marks=0x0000 nodes=13592 elements=4138 element_offset=0x17500 box_offset=0x98a00 root=0x1a8b5
known 0x7766df900 -> arena 0 + 0x142f900: v6 marks=0x8102 nodes=27 elements=16 element_offset=0x100 box_offset=0x500 root=0xcc
scan: 38797312 candidates at 64-byte alignment
scan: 2682 headers passed the layout check
scan: 315878912 bytes in those headers
scan: marks 0x0000: 4
scan: marks 0x8000: 251
scan: marks 0x8002: 1395
scan: marks 0x8004: 762
scan: marks 0x8102: 270
```

== predicate note ==
The first scan of this tree found 2,693 headers (0x8002: 1,406). The 11 extra were headers with a root word that the gate scanner rejects. The gate predicate (read-only, foxhound-polish branch ws/rt-m0, crates/victory-shader/examples/arena_scan.rs, Header::parse) requires (root & 7) in {4,5} and (root >> 3) < nodes. Adding that check removed exactly 11 and reproduced 2,682; no other predicate changed the count. This is the first correction recorded for this task.
