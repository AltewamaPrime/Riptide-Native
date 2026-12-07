command: cargo run --release -p riptide-loader --example run -- --exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe --cache C:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind --no-entry
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, rustc 1.98.1
result: bind-only, no entry, no title code. The prepared image and four title DLLs map; static TLS was redirected (index 2, 53,246 loads patched). Main binding: 1 HLE (accept stub), 476 host, 72 title, 38 missing; first missing is xmem.dll!XMemAlloc. Title DLLs: XboxBvhBuilder 55 host/2 missing, amd_fidelityfx 22 host, libHttpClient 198 host, Bink 58 host/2 missing.

```text
== stdout/stderr ==
[2m2026-12-02T04:17:36.746575Z[0m [32m INFO[0m [2mriptide_loader::tls[0m[2m:[0m static TLS redirected [3mindex[0m[2m=[0m2 [3mpatched[0m[2m=[0m53246
[2m2026-12-02T04:17:36.746615Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m image mapped [3mbase[0m[2m=[0m0x7ff88fe50000 [3mpreferred[0m[2m=[0m0x140000000 [3mpath[0m[2m=[0mC:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind\riptide-image-b99f876b74d4a77f.dll
[2m2026-12-02T04:17:36.761017Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m image mapped [3mbase[0m[2m=[0m0x7ff93cb70000 [3mpreferred[0m[2m=[0m0x180000000 [3mpath[0m[2m=[0mC:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind\riptide-image-2d3fbea0ca5034e7.dll
[2m2026-12-02T04:17:36.771618Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m image mapped [3mbase[0m[2m=[0m0x7ff977370000 [3mpreferred[0m[2m=[0m0x180000000 [3mpath[0m[2m=[0mC:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind\riptide-image-f2a1938cf34f2ba6.dll
[2m2026-12-02T04:17:36.784760Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m image mapped [3mbase[0m[2m=[0m0x7ff900450000 [3mpreferred[0m[2m=[0m0x180000000 [3mpath[0m[2m=[0mC:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind\riptide-image-45d7eba75627fecc.dll
[2m2026-12-02T04:17:36.794970Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m image mapped [3mbase[0m[2m=[0m0x7ff961530000 [3mpreferred[0m[2m=[0m0x180000000 [3mpath[0m[2m=[0mC:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind\riptide-image-cb71456919aada87.dll
[2m2026-12-02T04:17:36.801130Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m imports bound [3mhle[0m[2m=[0m1 [3mhost[0m[2m=[0m476 [3mmissing[0m[2m=[0m38
[2m2026-12-02T04:17:36.801235Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m imports bound [3mhle[0m[2m=[0m0 [3mhost[0m[2m=[0m55 [3mmissing[0m[2m=[0m2
[2m2026-12-02T04:17:36.801273Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m imports bound [3mhle[0m[2m=[0m0 [3mhost[0m[2m=[0m22 [3mmissing[0m[2m=[0m0
[2m2026-12-02T04:17:36.801818Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m imports bound [3mhle[0m[2m=[0m0 [3mhost[0m[2m=[0m198 [3mmissing[0m[2m=[0m0
[2m2026-12-02T04:17:36.802655Z[0m [32m INFO[0m [2mriptide_loader::win[0m[2m:[0m imports bound [3mhle[0m[2m=[0m0 [3mhost[0m[2m=[0m58 [3mmissing[0m[2m=[0m2
report: C:\Users\Nix\AppData\Local\Temp\opencode\riptide-bind\loader-report.txt
bound: hle=1 host=476 title=72 missing=38
first missing: xmem.dll!XMemAlloc
bind-only: entry not started

== loader-report.txt ==
mode: bind-only
first missing: xmem.dll!XMemAlloc
parsed: base=0x7ff88fe50000 entry=0x56a1ec8 imports=587 sections=10 tls=2
bound: hle=1 host=476 title=72 missing=38
title xboxbvhbuilder.dll: hle=0 host=55 title=0 missing=2
missing: xboxbvhbuilder.dll!d3d12_xs.dll!D3D12SerializeVersionedRootSignature
missing: xboxbvhbuilder.dll!xmem.dll!XMemVirtualQuery
title amd_fidelityfx_loader_xbox.dll: hle=0 host=22 title=0 missing=0
title libhttpclient.gdk.dll: hle=0 host=198 title=0 missing=0
title bink2scarlett.dll: hle=0 host=58 title=0 missing=2
missing: bink2scarlett.dll!xmem.dll!XMemFree
missing: bink2scarlett.dll!xmem.dll!XMemAlloc
missing: xmem.dll!XMemAlloc
missing: xmem.dll!XMemAllocDefault
missing: xmem.dll!XMemAllocatePhysicalPages
missing: xmem.dll!XMemFree
missing: xmem.dll!XMemFreeDefault
missing: xmem.dll!XMemFreePhysicalPages
missing: xmem.dll!XMemGetWorkingSetStatistics
missing: xmem.dll!XMemIsToolsMemAvailable
missing: xmem.dll!XMemMapPhysicalPages
missing: xmem.dll!XMemMapPhysicalPagesScatter
missing: xmem.dll!XMemTransferMemory
missing: xmem.dll!XMemVirtualAlloc
missing: d3d12_xs.dll!D3D12ConfigureVirtualMemoryX
missing: d3d12_xs.dll!D3D12SerializeVersionedRootSignature
missing: d3d12_xs.dll!D3D12XboxCreateDevice
missing: GameInput.dll!#1
missing: chad.dll!XDspActivate
missing: chad.dll!XDspConnectWithMaximumStreamLimit
missing: chad.dll!XDspDeactivate
missing: chad.dll!XDspDisconnect
missing: chad.dll!XDspSubmitCommand
missing: xg_xs.dll!XGCreateTextureComputer
missing: xg_xs.dll!XGSuggestSwizzleMode
missing: XCRDAPI.dll!DStorageGetFactory
missing: xapu.dll!XApuConnect
missing: xapu.dll!XApuDequeueResult
missing: xapu.dll!XApuDisconnect
missing: xapu.dll!XApuEnqueueCommand
missing: xapu.dll!XApuGetResultCount
missing: AcpHal.dll!AcpHalAllocateShapeContexts
missing: AcpHal.dll!AcpHalCreate
missing: AcpHal.dll!AcpHalReleaseShapeContexts
missing: AcpHal.dll!ApuAlloc
missing: AcpHal.dll!ApuCreateHeap
missing: AcpHal.dll!ApuFree
missing: AcpHal.dll!ApuIsVirtualAddressValid
missing: AcpHal.dll!ApuMapApuAddress
missing: AcpHal.dll!ApuMapVirtualAddress
```

== note ==
No title entry point ran, no TLS callback of the title ran, and no game lock was needed: the loader maps prepared copies (entry 0, imports cleared) and writes IAT slots only. The live entry run still needs the lock and a confirmation.
