command: tools/run-bounded.ps1 -TimeoutSeconds 120 -RealDevice with RIPTIDE_NATIVE_PACK=pack-new-7.hsh RIPTIDE_ACCT_HOOK=1 RIPTIDE_ROW_PROBE=1 RIPTIDE_WATCHDOG=20
date: 2026-12-07
host: Windows 11 Pro 10.0.26200 (DESKTOP-6E325B7); AMD Ryzen 7 7800X3D 8-Core Processor; NVIDIA GeForce RTX 5080; Rust 1.98.1 (x86_64-pc-windows-msvc)
result: the branch is level with master (37 commits merged, one generated-file conflict) and pack-new-7 is verified, but the frame-103 foreign-node fault is unchanged and now names a .text RVA
title: Master merged, pack rebuilt, and the fault that survives both (#1381, #1421)

```text
git merge origin/master  -> 58784cb1 (37 commits)
cargo build -p riptide-render --bin native_pack --release
native_pack --merge-manifest --allow-partial pack-new-7.hsh ...
```

# Master merged, pack rebuilt, and the fault that survives both

The branch had drifted 37 commits behind master. Merging it was safe: the only
conflict was the generated `docs/evidence/INDEX.md`, regenerated with the index
tool. `evidence-check -Changed origin/master -Strict` then passed once two of my
own entries carried the fenced block that strict mode requires.

`pack-new-7.hsh` (432,410,541 bytes) was rebuilt from the same dumps and
manifests as `pack-new-6`, and the loader verified its fingerprint:

```
NATIVE-PACK loaded 432410541 bytes ... fingerprint=verified
```

## The fault is unchanged

A baseline run with the merged tree and the new pack drew frames and then hit the
same foreign-node fault at frame 103:

```
EXCEPTION first code=0xc0000005 rip=<host> info0=0x1 info1=0x7ff8f023d410
INSERT-FAULT node=0x7ff8f023d410 node0=0x54415541564157cc node8=0x28ec834853555756
```

The node is a title-image address at RVA `0x23d410` (the image base in this run
was `0x7ff8f0000000`), i.e. code bytes inside the allocator's bucket list. Master
does not fix it.

## The guard: predicate right, refusal wrong

The arena guard now accepts real nodes:

```
ERASE-ARENA n=0 node=0xdf947f010 span=0xdf947d450 page=0xdf947e460 word=0xdf947f015 valid=true
ERASE-ARENA n=1 node=0xdf947f070 span=0xdf947d450 page=0xdf947e460 word=0xdf947e465 valid=true
```

and refuses the `node=0` calls that follow, which kills the title at frame 1: the
allocator stops handing out memory. The refusal must reproduce the helper's own
empty-bucket behaviour instead of returning not-found, so the guard stays gated
and off (tracked in #1421).

Two trampoline facts were learned the hard way: `rcx` and `r8` must survive the
classify call (the helper writes `[rcx+r8*8+8]` at `0x538d722`), and three pushes
keep the stack 16-byte aligned.

## Counters

| metric | value |
| --- | --- |
| commits merged | 37 |
| merge conflicts | 1 (generated index) |
| pack | `pack-new-7.hsh` 432,410,541 B, fingerprint verified |
| baseline last frame | 103 (fault) |
| guard run | frame 1 (allocation stalled) |
| watchdog | 20 s, fired once cleanly on a wedge at frame 108 |
