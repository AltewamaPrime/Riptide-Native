# 0022: QAPI task queue provider (XTaskQueue/XAsync) as a boot instrument

- Status: accepted for implementation (2026-12-02, run 74)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0021 (trace-session canary), `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`

## Context

The title's trace registration at `0x247942b` calls `0x5c8f990`, which tail-jumps
into `0x4deb500` and expects a callback to run on the runtime's task queue. Our
`QueryApiImpl` returned `NOT_SUPPORTED` for the provider `073b7dcb`
(`XThreadingImpl`/`XTaskQueue*`), so the registration ran synchronously and the
caller walked into the `+0x247af2d` assert. The translator implements the
provider in `victory-hle/src/modules/xasync.rs` and its title does not reach the
assert; its trace global becomes `0x84010000`, trace count 2, arrays nonzero.

## Decision

Port the translator's task queue/XAsync implementation as a boot instrument:

- the static `073b7dcb` provider object with the same method table (XAsync and
  XTaskQueue);
- the same queue/port/worker/callback completion rules: manual ports run on
  `Dispatch`, thread-pool ports run on a worker, the process queue is
  per-process, delayed callbacks and terminate/monitor semantics are kept;
- `QueryApiImpl` returns the object for `(073b7dcb, 073b7dcb)`;
- every implemented provider method has a `SignatureClaim` and the provider
  method names are checked against the claim table;
- unit tests for manual dispatch, thread-pool completion, delayed callbacks,
  terminate and process queue, plus a query dispatch test.

## Evidence

`cargo test -p riptide-loader` is 98 passed; clippy clean.

Native run 74 (`RIPTIDE_TRACE_WATCH=1`, real device, lock held) with the provider
in place:

```text
TRACE-WATCH title+0x75e6ff0=0x0 count=0 array0=0x0 array1=0x0
TRACE-WATCH title+0x75e6ff0=0x0 count=2 array0=0xd0191ec00 array1=0xd0191ed80
BREAKPOINT rip=...+0x247af2d
```

The trace registration now runs asynchronously: count 2 and both array pointers
are nonzero. The global is **0x0**, not the translator's `0x84010000`, and
`+0x247af2d` is still reached. The difference is recorded, not forced.

## Consequences

- The task queue provider is accepted as real asynchronous infrastructure.
- The trace global remains a separate prerequisite: the buffer base/callback
  completion (or a title allocation at `0x84010000`) is not yet produced by the
  port. Do not force the value, fake a session, or split the memory model.
- No renderer change, no slot 41, no bind copy.
