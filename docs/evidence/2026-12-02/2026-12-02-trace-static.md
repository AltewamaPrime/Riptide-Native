# Trace base static half (2026-12-02, #13)

The 0x10000 allocation at `+0x24786be` is not the trace base. This note names the
64 MiB block and the deferred filter's trigger without a live run.

## The 64 MiB block is a host pool/shadow block, not the 0x10000 XMem call

Our run 77 and translator run 73 allocate the same 0x10000 buffer:

```text
XMEM-VIRTUAL request base=0x0 size=0x10000 kind=0x20401000 flags=0x283 protect=0x42404 from=game_scarlett_master.exe+0x24786be
result -> 0xdd2b00000
```

Translator run 73 logs the same `0xdd2b00000+0x10000`, then at 15:36:12.353038
`victory_gpu::copystat: a block of ours of 64 MB or more made ... mb=64`, then
`title+0x75e6ff0 = 0x84010000` and the trace arrays. `copystat::big` is the
translator's own allocator accounting: the block is a host allocation made by the
port, not by the title's 0x10000 request.

## Title request it serves

The title's memory layout (our run 77 XMem trace) has the 0x283 40-bit pool:

```text
XMEM-VIRTUAL request base=0x0 size=0x89700000 kind=0x20003000 flags=0x283 protect=0x2404 from=game_scarlett_master.exe+0x1e1d4db
result -> 0xd49400000
```

The trace arrays are in the 0x183 pool at `0xd0191ec00`/`0xd0191ed80`; the 0x10000
buffer is at the end of the 0x283 pool (`0xdd2b00000`). The translator's
`0x84010000` is in the same 0x283 pool's address space, and its arrays are exactly
`0xd00000000` below ours. The 64 MiB block is therefore a **host block backing the
0x283 title pool**, and the deferred filter's range `{0, 0x4000000}` is one 64 MiB
block in it. The title call is the `XMemVirtualAlloc` of the 0x283 pool
(`game_scarlett_master.exe+0x1e1d4db`, size `0x89700000`, flags `0x283`), not a
trace-specific resource and not the 0x10000 allocation.

Our xmem reserves the 0x283 pool as one `VirtualAlloc2` region at `0xd49400000`
and has no 64 MiB host-block split. The translator's pool does; one block is at
`0x84010000`, so the port-relative expectation is `0xd84010000` if the block sits at
the same offset. Do not force that value: it is an allocation result, not a literal.

## The deferred filter's trigger

`0x56a2a60` is registered at `0x247ad64` through `0x5c8f990` with the range
`{0, 0x4000000}`. Its body checks a **status/address word** (`edx & 0xc000 ==
0x8000`), calls the next handler `[r9]` to map the page, and stores the returned
base in `[r8]` and `title+0x75e6ff0` (`0x56a2aca`). Other registrations in the same
chain (`0x58865b0`, `0x5eb2730`) check GPU VA ranges and block base/end pairs, not
exception pointers.

- It is **not an OS guard-page fault**: run 76 logs no `STATUS_GUARD_PAGE_VIOLATION`
  and no unwatched guard fault; the title imports no vectored-exception API.
- It is **not an XTaskQueue callback**: the queue is created but never submitted or
  dispatched (`QUEUE-TRACE create` only), and the filter is registered through the
  title's `0x5c8f990` chain, not the provider.
- It is the title's **memory mapping/commit callback** for a title VA range. The
  next handler maps the page and returns the base; the filter updates the cursor.
  The 64 MiB pool block is the range it maps.

## Next static/diagnostic check

Log the translator's `copystat` block address/name and the title call under it (the
diagnostics build can name the allocation), and log our 0x283 pool sub-block maps.
Do not add a translator-specific 64 MiB block to make the global nonzero.
