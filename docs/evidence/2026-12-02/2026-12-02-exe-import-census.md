command: python tools/pe_census.py "C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe"
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, Python 3.13.15 , pefile 2024.8.26
result: the title imports all 12 XMem* functions, D3D12ConfigureVirtualMemoryX and D3D12XboxCreateDevice, and exports __XMemAllocationHooks__. No official GDK header was found locally, so signatures below are the reference implementation's, not a Microsoft header.

```text
file: C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe
machine: 0x8664
image_base: 0x140000000
entry_rva: 0x56a1ec8
sections: 10
imported_dlls: 68; delay_imported_dlls: 0
imported_symbols: 587

== memory-relevant imports ==

[AcpHal.dll]
  AcpHalAllocateShapeContexts
  ApuCreateHeap
  ApuFree
  ApuIsVirtualAddressValid
  ApuMapApuAddress
  ApuMapVirtualAddress

[api-ms-win-core-com-l1-1-0.dll]
  CoTaskMemFree

[api-ms-win-core-file-l1-1-0.dll]
  GetDiskFreeSpaceExW

[api-ms-win-core-heap-l2-1-0.dll]
  LocalFree

[api-ms-win-core-libraryloader-l1-2-0.dll]
  FreeLibrary

[api-ms-win-core-memory-l1-1-0.dll]
  VirtualAlloc
  VirtualFree
  VirtualQueryEx

[api-ms-win-core-rtlsupport-l1-1-0.dll]
  RtlVirtualUnwind

[api-ms-win-core-synch-l1-1-0.dll]
  CreateSemaphoreExW
  DeleteCriticalSection
  EnterCriticalSection
  InitializeCriticalSection
  InitializeCriticalSectionAndSpinCount
  LeaveCriticalSection
  ReleaseSemaphore

[api-ms-win-core-synch-l1-2-1.dll]
  CreateSemaphoreW

[api-ms-win-crt-heap-l1-1-0.dll]
  free

[Bink2Scarlett.dll]
  BinkFreeGlobals

[d3d12_xs.dll]
  D3D12ConfigureVirtualMemoryX

[MSVCP140.dll]
  ?_Syserror_map@std@@YAPEBDH@Z
  ?_Winerror_map@std@@YAHH@Z

[WS2_32.dll]
  freeaddrinfo

[xmem.dll]
  XMemAlloc
  XMemAllocatePhysicalPages
  XMemAllocDefault
  XMemFree
  XMemFreeDefault
  XMemFreePhysicalPages
  XMemGetWorkingSetStatistics
  XMemIsToolsMemAvailable
  XMemMapPhysicalPages
  XMemMapPhysicalPagesScatter
  XMemTransferMemory
  XMemVirtualAlloc

== xmem.dll imports ==
[xmem.dll]
  XMemAlloc
  XMemAllocatePhysicalPages
  XMemAllocDefault
  XMemFree
  XMemFreeDefault
  XMemFreePhysicalPages
  XMemGetWorkingSetStatistics
  XMemIsToolsMemAvailable
  XMemMapPhysicalPages
  XMemMapPhysicalPagesScatter
  XMemTransferMemory
  XMemVirtualAlloc

== d3d12 / xg / bvh imports ==
[d3d12_xs.dll]
  D3D12ConfigureVirtualMemoryX
  D3D12SerializeVersionedRootSignature
  D3D12XboxCreateDevice
[XboxBvhBuilder.dll]
  ??0XboxBvhBuilder@@QEAA@PEAUID3D12Device11@@_N@Z
  ??1XboxBvhBuilder@@QEAA@XZ
  ?BuildRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList6@@IPEBUD3D12XBOX_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_BATCHED_DESC2@@@Z
  ?CopyRaytracingAccelerationStructure@XboxBvhBuilder@@QEAAXPEAUID3D12GraphicsCommandList4@@_K1W4D3D12_RAYTRACING_ACCELERATION_STRUCTURE_COPY_MODE@@@Z
  ?GetRaytracingAccelerationStructurePrebuildInfo@XboxBvhBuilder@@QEAAXPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_INPUTS@@PEBUD3D12XBOX_XDXR_STREAM_DESC@@PEAUD3D12_RAYTRACING_ACCELERATION_STRUCTURE_PREBUILD_INFO@@@Z
  ?RehydrateRaytracingAccelerationStructureBatched2X@XboxBvhBuilder@@QEAAJPEAUID3D12GraphicsCommandList8@@IPEBUD3D12_BUILD_RAYTRACING_ACCELERATION_STRUCTURE_DESC@@PEB_K@Z
  ?Set64BitMortonCodes@XboxBvhBuilder@@QEAAX_N@Z
[xg_xs.dll]
  XGCreateTextureComputer
  XGSuggestSwizzleMode

== exports ==
  __XMemAllocationHooks__ rva=0x6844380
```

== note on source ==
The import names are the title's; the signatures and semantics in ADR 0002 come from the reference HLE (foxhound-polish/crates/victory-hle/src/modules/xmem.rs) and are labelled there. This file contains names and RVAs only, no game bytes.
