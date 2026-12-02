# Breakpad upload blocked, dumps deleted, console root-signature flags dropped (2026-12-02, #57/#61)

Two bounded runs after the fixes: run 88 (upload block + flag mask) and run 89
(adds `Device.CreateRootSignature`). Both reach the same XboxBvhBuilder path, both
refuse the upload, both delete the dump, and both remain at **0 draws**.

## Upload and dump retention (#57, ADR 0024)

The title imports the WinHTTP set from `WINHTTP.dll` (`WinHttpConnect`,
`WinHttpOpen`, `WinHttpOpenRequest`, `WinHttpSendRequest`, `WinHttpReceiveResponse`,
`WinHttpReadData`, ...). The breakpad log names `http_upload.cc` and
`WinHttpReadData()`. `WinHttpConnect` is the narrowest point that sees the host name.

Observed before the fix:

- Run 87 retained `03331f65-e10e-45a1-a97f-0dc62af3de3f.dmp` (21,821,166 bytes).
- Run 87 logged `HTTP Return code: 200`, `result: 1`, and the response
  `{"response":"ok",...}` after a **21,826,192**-byte payload.
- The maintainer found **80+** dumps across the `riptide-live-8..87`, `det*` and
  `pre-e679*` caches and deleted the older ones; run 87's dump was kept for analysis.

After the fix, run 88 and run 89 each log exactly:

```text
NET-REFUSE api=WinHttpConnect host="submit.backtrace.io" count=1 -> ERROR_WINHTTP_NAME_NOT_RESOLVED (12007)
DUMPS removed=1 bytes=21771158 crash_logs=1 ...      # run 88
DUMPS removed=1 bytes=21764696 crash_logs=1 ...      # run 89
```

Neither log has `HTTP Return code`, `result:`, or `WinHttpReadData` after the
refusal; the `temp` directory is empty after the launcher's cleanup. Run 87 is the
only upload that left, and it left before this block existed.

## Console root-signature flags (#57, ADR 0025)

Run 88/89 log the exact description the title built:

```text
ROOT-SIG version=0x2 params=3 samplers=0 flags=0x3000000 -> 0x0
ROOT-SIG console flags dropped 0x3000000 & !0xff000000 = 0x0 count=1
```

The console sets bits 24-25 (`0x0300_0000`). The translator's
`victory-gpu/src/root.rs` drops `CONSOLE_FLAGS = 0xff00_0000` before calling the host
serializer; the loader now does the same on a copy and forwards to
`d3d12.dll!D3D12SerializeVersionedRootSignature`. The `E_INVALIDARG` is gone.

## Device.CreateRootSignature (#61)

With the serializer fixed, the title calls the console method:

```text
D3D12-ROOT-SIG object=0x1e1b84f9150 node_mask=1 bytes=140
```

The wrapper forwards console slot 16 to the host `ID3D12Device` slot 16 and returns
the host object. It is not a fake object.

## Next wall

The next call is console device slot `0x1f0` (62), from `xboxbvhbuilder.dll+0xc4e4`:

```text
MISSING-D3D12 Device.Unknown from xboxbvhbuilder.dll+0xc4e4 -> E_NOTIMPL
```

The disassembly at `xboxbvhbuilder.dll+0xc4be` loads `[rax+0x1f0]`. The translator
names that slot: `victory-gpu/src/device.rs:534`
`f[62] = pipeline::create_compute_x; // 0x1f0`, whose contract is the compute
description plus console extensions `(desc, extension_count, extensions, iid, out)`
(`victory-gpu/src/pipeline.rs:695-708`). That is the console compute-PSO translation,
the description builder's territory (#44, @Quat3rnion); it is the wall before the
first `ExecuteCommandLists` and therefore before the submit recorder.
