# Per-call fence oracle and the post-pool CBV input

**Run:** `riptide-probe-59-per-call-clean` (2026-12-03), bounded, one title instance.

```powershell
$env:RIPTIDE_DEVICE_REMOVED_PROBE = '1'
$env:RIPTIDE_FENCE_ORACLE = '1'
$env:RIPTIDE_CBV_PROBE = '1'
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe 'C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe' `
  -Cache "$env:LOCALAPPDATA\Temp\opencode\riptide-probe-59-per-call-clean" -RealDevice
```

No constant in `d3d12_xs.rs` changed. The run added only probes: the per-call
fence read (`fence_oracle_call`), the CBV input log (`RIPTIDE_CBV_PROBE`), and
`oracle_after_call` at the host-call sites. The 53-PSO run stands.

## Reason probe `this` fix

The first attempt (run 58) called `GetDeviceRemovedReason` through
`probe_device_removed` with a command-list or queue pointer as `this`; that read
a foreign vtable and reported `0x00000011` / `0x00000014` on `List.Close`, and
consumed the first-reason flag. `oracle_after_call` now reads only the fence;
the reason probe is called only where a real host **device** pointer is held.
The queue sites resolve it through `QueueObject::device`. Run 59 has exactly two
reason lines, both `0x887A0001`, and the first is the CBV:

```text
5434: DEVICE-REMOVED first=true  label=Device.CreateConstantBufferView reason=0x887a0001 (DXGI_ERROR_INVALID_CALL)
5440: DEVICE-REMOVED first=false label=Device.CreateRootSignature         reason=0x887a0001 (DXGI_ERROR_INVALID_CALL)
```

## Per-call oracle: the COPY queue is not the flip

The oracle's first queue was created at line 107. The post-pool COPY queue at
line 5429 produced no per-call line because the value did not change; the CBV
after it did:

```text
107:  FENCE-ORACLE call=CreateCommandQueue host=0x2585ca26fc0 completed=0x1 previous=0x0 removed=false first=false
5429: D3D12-QUEUE created source=CreateCommandQueue host=0x258478fb100 kind=3 (COPY) priority=0 flags=0x0 node_mask=1
5430: CBV-PROBE ...
5432: DEBUG-STRING code=0x40010006 "D3D12: Removing Device.\n"
5435: FENCE-ORACLE stage=CBV completed=0xffffffffffffffff removed=true first=true
5436: FENCE-ORACLE call=Device.CreateConstantBufferView host=0x2585ca26fc0 completed=0xffffffffffffffff previous=0x1 removed=true first=false
```

The first completed-value change is therefore the CBV call, not
`CreateCommandQueue` for the COPY queue. `signal_hr=0x0` on the oracle init is a
real `S_OK` (the earlier `0xeff4bab8` was the wrong fence slot).

## The two CBV inputs

### Pre-pool CBV: a null descriptor

```text
CBV-PROBE handle=0x24870140 host_handle=0x25904de0140 offset=0x140 index=10 stride=32
  shadow_bytes=10485760 logical_bytes=39845888 host_bytes=32000000
  in_shadow=true in_host=true buffer_location=0x0 size_in_bytes=0x0
  location_256_aligned=true size_multiple_256=true size_in_cbv_limit=false
  desc=[0x0,0x0,0x0,0x0] pool=none resource=none
```

`BufferLocation=0` and `SizeInBytes=0`: there is no real constant buffer here.
It proves the slot exists, not that a title buffer was translated.

### Post-pool CBV: the first real descriptor

```text
CBV-PROBE handle=0x24870320 host_handle=0x25904de0320 offset=0x320 index=25 stride=32
  shadow_bytes=10485760 logical_bytes=39845888 host_bytes=32000000
  in_shadow=true in_host=true buffer_location=0xd49401b00 size_in_bytes=0x80
  location_256_aligned=true size_multiple_256=false size_in_cbv_limit=true
  desc=[0x49401b00,0xd,0x80,0x7ff8] pool=none resource=none
```

- **Destination handle:** `0x24870320`, host handle `0x25904de0320`.
- **Inside the 10 MiB shadow:** yes (`in_shadow=true`, offset `0x320`, index 25,
  stride 32). **Inside the 32 MB host heap:** yes (`in_host=true`). There is no
  out-of-range CPU handle and no descriptor write outside the shadow.
- **`BufferLocation`:** `0xd49401b00`, 256-byte aligned.
- **`SizeInBytes`:** `0x80` (128), **not a multiple of 256**.
- **Pool:** not the registered `RegisterPagePool` range at `0xe1c800000`
  (`pool=none`). It is in the title pool the run reached with
  `POOL-CURSOR start pool=0xd49400000 block=0xd4b410000 offset=0x2010000`.
- **Host resource:** `resource=none`; no registered resource contains
  `0xd49401b00`, so there is no `GetGPUVirtualAddress` to compare it with. The
  placed views at `0xd49400000` (width 6144) and `0xd49401800` (width 768) both
  reported `DESC-PLACED-RESOURCE unavailable ... no host resource at this title
  address`.

## Recorded call and invalid argument

- **Call:** `Device.CreateConstantBufferView` (PC slot 17).
- **Invalid argument:** `SizeInBytes=0x80` is not a multiple of the host's
  required 256 bytes. The host removes the device with
  `DXGI_ERROR_INVALID_CALL` in the same call.
- **Second, structural fault:** `BufferLocation=0xd49401b00` is the console/title
  VA, not a host resource's GPU VA, and no host resource contains it. The
  descriptor was passed byte-equal to the console one; the address was not
  translated. The translator does not forward this descriptor: it records
  `View::Constant(address, size)` and rebuilds a 256-byte-aligned copy in upload
  memory (`public-v082/crates/victory-gpu/src/draw.rs:4725-4730`, `:4970-4980`;
  `descriptor.rs:1813-1818`).

The first-stage removal is the CBV, and the invalid argument is its
`SizeInBytes`; the untranslated `BufferLocation` is the reason the descriptor
cannot be forwarded verbatim.

No dump retained (the launcher removed the 22,292,330-byte dump; cache `temp`
empty), no upload.
