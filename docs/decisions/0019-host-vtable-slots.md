# 0019: Host device vtable slots are the PC order

- Status: accepted (2026-12-02, after run 64)
- Date: 2026-12-02
- Deciders: maintainer, lead engineer
- Related: ADR 0018 (shadow content), `docs/evidence/2026-12-02/2026-12-02-creation-av-determinism.md`

## Context

The console device table and the host `ID3D12Device` table are both the standard PC
order. `host_method(object, slot)` indexes `vtable[slot]` directly; `Release` is slot 2,
`CreateCommandAllocator` slot 9, `CreateCommandQueue` slot 8. The console objects the
title sees are built with the same numbering (`table[9]`, `table[17]`, `table[18]`,
`table[19]`, `table[20]`, `table[21]` in `device_vtable`).

The view path nevertheless called the host at slots 15-19, which are
`GetDescriptorHandleIncrementSize`, `CreateRootSignature`, `CreateConstantBufferView`,
`CreateShaderResourceView` and `CreateUnorderedAccessView`. A comment claimed the console
table was shifted by two slots. It is not.

## Evidence

Run 63 logged the first failed call after the placed SRV and UAV:

```text
D3D12-ALLOCATOR host create failed kind=0 hr=0x887a0005 reason=0x887a0001
from=game_scarlett_master.exe+0x161d0a3
```

`0x887a0005` is `DXGI_ERROR_DEVICE_REMOVED`; `0x887a0001` is
`DXGI_ERROR_INVALID_CALL`. The placed SRV at `0x2478f85` had called host slot 16
(`CreateRootSignature`) with a view description and `blob_len = host_handle`; the UAV had
called slot 17 (`CreateConstantBufferView`) with a null handle. The host removed the
device. The allocator then failed, `0x161cef0` returned false, and the title took
`0x247934c: je 0x24787a9` with `ESI=0`, returning `AL=0` to the assert at `0x19f4f58`.

Run 64 with the corrected slots: views call host slots 18/19, every allocator succeeds,
the `0x19f4f58` assert is gone, and the next stop is the still-missing
`GetResourceAllocationInfo` at slot 25.

## Decision

- The console device table and the host device table use the same PC slots. There is no
  console shift for the device.
- View host slots: CBV 17, SRV 18, UAV 19, RTV 20, DSV 21; placed SRV 18, placed UAV 19.
- A host call must be named by the PC method and its slot verified against the table, not
  inferred from a shift.

## Consequences

- The view path now reaches the real host methods; the descriptor copied to the shadow is
  the descriptor the host wrote, not leftovers from a wrong call.
- The next initialisation stop is a genuinely missing device method
  (`GetResourceAllocationInfo`, slot 25), which must be implemented with the real host
  allocation info rather than fabricated.
- No bind copy is enabled by this decision; the bind path stays gated.
