# The `+0x24840c5` AV was a missing `CreateQueryHeap`; the "four" is a title ring

**Runs:** 86 (diagnosis), 87–90 (fix and next wall), 2026-12-03.
**Command (every run):**

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-90-alloc-refused -RealDevice
```

Logs: `%TEMP%\opencode\riptide-probe-86-device\stderr.log` … `riptide-probe-90-alloc-refused\stderr.log`.
No dump retained; no upload.

## The producer, and why only four entries

The table at `r14+0x270` is filled by one function at `game_scarlett_master.exe+0x247af60`.
It is not a loop with an HLE-derived bound; it is a fixed **4 + 4** unrolled pair:

```text
+0x247afbb  edx = [r14+0x188]   ; 0x800 = 2048
+0x247afc6  [r14+0x270] = alloc(mode=2, size=0x800)   ; four times
+0x247b0d5  edx = [r14+0x18c]   ; 0x99c = 2460
+0x247b0ed  [r14+0x290] = alloc(mode=1, size=0x99c)   ; four times
```

At the AV (`riptide-probe-83`/`84`) the runtime values were:

```text
size_bank0 (r14+0x188) = 0x800
size_bank1 (r14+0x18c) = 0x99c
free_mask  (+0x6891a08) = 0xffffffe0   ; 29 free slots, 5 held
```

So `four` is a title constant (two ring banks of four), not a count we returned.
The four bank-1 entries were null because their allocator path failed.

## The allocator path, and the missing HLE call

`+0x19f48e0` allocates a 0x70 console object (`+0x5cabd50` then `+0x320090`).
Mode 2 (bank 0) allocates a CPU buffer at `+0x48`. Mode 1 (bank 1) reaches
`+0x2481aa0`, which:

```text
+0x2481b2b  call [device_vtable + 0x138]   ; slot 39 = CreateQueryHeap
+0x2481bce  call [device_vtable + 0x0d8]   ; slot 27 = CreateCommittedResource
```

Run 86 logged:

```text
MISSING-D3D12 Device.CreateQueryHeap from game_scarlett_master.exe+0x2481b31 -> E_NOTIMPL
```

Both slots were `missing_device!` stubs, so `CreateQueryHeap` returned
`E_NOTIMPL`, the mode-1 object was destroyed, the four `r14+0x290` entries stayed
zero, and the consumer faulted on the first one:

```text
+0x24840bd  mov rax, [r14 + rax*8 + 0x290]   ; rax = 0
+0x24840c5  mov rcx, [rax + 0x48]            ; AV, info1 = 0x48
```

The console descriptions are the PC forms. `CreateQueryHeap` receives
`{kind=0, count=2460, node_mask=1}` and `IID_ID3D12QueryHeap`
`{0d9658ae-ed45-469e-a61d-970ec583cab4}` (verified against
`C:\Program Files (x86)\Windows Kits\10\Include\10.0.26100.0\um\d3d12.h:35705`).
`CreateCommittedResource` receives a READBACK heap, a BUFFER descriptor
(`width = count*8 = 19680`), state `0x400` (COPY_DEST) and `IID_ID3D12Resource`
`{696442be-a72e-4059-bc79-5b5c98040fad}` (read from the title at `+0x63fa690`).

## Implemented

`crates/riptide-loader/src/hle/d3d12_xs.rs`:

- slot 39 `create_query_heap`: forwards to the host with `IID_ID3D12QueryHeap`
  and returns the host object (the title keeps it opaque).
- slot 27 `create_committed_resource`: forwards to the host with
  `host_resource_desc` and wraps the host resource in `ResourceObject`
  (`finish_resource`), so the title's later `Map` uses the existing vtable.
- Tests (written first, then implemented):
  `create_query_heap_forwards_the_host_object` and
  `create_committed_resource_forwards_and_wraps_the_host_resource`.
  The second test caught a real deviation: the heap pointer must be forwarded,
  not a copy.
- `resource_at` no longer matches a committed resource for a zero title
  address; committed resources have no title address. This fixed the
  address-0 placed view binding to an unrelated 3840×2160 texture and removing
  the device.
- A placed texture view that names its resource only by the 14-dword record
  (address 0) now creates a committed host resource from that record instead of
  being refused as "title address is zero".

## Run results

Run 87 (first fix):

```text
D3D12-QUERY-HEAP kind=0 count=2460 node_mask=1 host=... hr=0x0
D3D12-RESOURCE CreateCommittedResource heap_type=3 ... width=19680 ... hr=0x0
(4 pairs)
```

The `+0x24840c5` AV no longer occurs. Run 87 then removed the device at
`Device.CreatePlacedSRVX` (address 0 bound to the wrong resource).

Run 88 (after `resource_at`): `removed=0`, `pso=53`, `break_ab=0`,
`break_cc=0`; address-0 views still refused.

Run 89 (record view): address-0 views create real 1280×720 format-67 textures.

Run 90: `removed=0`, `pso=53`, `break_ab=0`, `break_cc=0`, no AV. The first
failure is now:

```text
D3D12-ALLOC size=18446744073709551615 alignment=65536 visible=1 count=1
D3D12-ALLOC refused index=0 dimension=3 width=2560 height=1440 depth=1 mips=1
  format=86 sample=1 quality=0 layout=0x0 flags=0x5
BREAKPOINT rip=... game_scarlett_master.exe+0x344196
```

`format=86` is `DXGI_FORMAT_B5G5R5A1_UNORM`
(`dxgiformat.h`), and `flags=0x5` is render-target | unordered-access. The host
refuses the allocation. The reference already solves this:
`public-v082/crates/victory-gpu/src/resource.rs:268-269` maps
`86 -> 28`, `115 -> 28` and `67 -> 10` for RT/UAV targets, and its view side
must name the stand-in too.

## Open records

- Placed-resource contents are still unfilled until first use.
- `#344 pitch_texels` stays queued; no `xg.rs` change until the title call site
  is checked.
- Next wall: the `target_format` stand-ins (resource and view) for console
  16-bit targets 86/115 and R9G9B9E5 (67); then the title breakpoint at
  `+0x344196`.
