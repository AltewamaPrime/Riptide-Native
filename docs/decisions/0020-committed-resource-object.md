# 0020: A resource-returning device call hands out a console resource object

- Status: accepted (2026-12-02, after runs 66/67)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0015 (write-heavy backing), ADR 0019 (host slots), `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`

## Context

`CreateCommittedResource3` (console slot 127) creates a host `ID3D12Resource`. The title
stores the returned pointer and later passes it to our device's view methods
(`CreateShaderResourceView`, `CreateRenderTargetView`, `CreateUnorderedAccessView`). Our
view path expects a console `ResourceObject`: a vtable of ours and a `host` field it can
forward to the host descriptor call.

Run 66 passed the raw host pointer through. The next view calls rejected it:

```text
D3D12-VIEW Device.CreateShaderResourceView reject resource=...
vtable=0x7ff90ffa89d0 expected=0x7ff664319390 host=0x2a795023
```

`0x7ff90ffa89d0` is the host `ID3D12Resource` vtable; `0x2a795023` is not a console host
pointer. The title then reached its own assert because the views were never made.

## Decision

Every device call that returns a resource hands out a console `ResourceObject` built by
`finish_resource`: vtable of ours, console description, `host` pointer, owning device,
title address and host GPU address. The raw host interface pointer is never written into
the title's `out`.

- A committed resource has no title address; its `title_address` is 0. The placed-view
  lookup only matches a nonzero view address, so the 0 entry is not selected.
- The host GPU address comes from host slot 11 (`GetGPUVirtualAddress`), as for the
  placed path.
- The host resource is owned by the wrapper; releasing the wrapper releases it.

## Evidence

Run 67 wraps the two 3840x2160 back buffers: both views are accepted, the RTV/UAV/SRV
descriptors are created, and the first back-buffer SRV is byte-equal to a direct host
call:

```text
DESC-EQUALITY label=Device.CreateShaderResourceView placed=true equal=true
```

## Consequences

- The shadow/view path sees a console object for every resource, whether placed or
  committed.
- A view created against a committed resource is now testable by the same equality
  checker.
- The next stop is not a view error: it is the title's span assert at `0x247af2d`, which
  needs its range named before any change.
