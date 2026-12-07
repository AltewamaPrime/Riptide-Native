command: python tools/analyze_xmem_trace.py "C:\Users\Nix\Desktop\VIctory-research\traces\2026-12-02\xmem-boot.jsonl"
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, Python 3.13.15
result: the trace has 37,142 call records over frames 0..5790. The 185 MB reservation is a separate boot heap at 0x1e7a0000; the 2,366,864,256-byte run at 0xe1fe00000 is mapped by 36,146 single-page maps, all at frame 89, onto 6,345 unique physical pages (396.6 MiB) with 29,801 aliases. The set is contiguous, the call order is not ascending, and there are no physical frees.

```text
== tool output ==
== run ==
date: 2026-12-02T03:08:59Z
layer: victory-hle 0.1.0
build_sha256: 883ba64bde360a02b094d44802136e3ed6d290941de8ae74f74cd3c9013a4c22
title_sha256: e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993
profile: Xbox Series X
console: series-x
title_id: 0x7952987a
calls: 37142 frames: 0 .. 5790
frame 0 calls: 37

== calls by function ==
XMemMapPhysicalPages: 36152
XMemMapPhysicalPagesScatter: 909
XMemAlloc: 30
XMemGetWorkingSetStatistics: 24
XMemVirtualAlloc: 19
VirtualFree: 4
XMemAllocatePhysicalPages: 3
D3D12ConfigureVirtualMemoryX: 1

== frame 0 calls by function ==
XMemVirtualAlloc: 15
XMemAlloc: 7
XMemMapPhysicalPages: 6
VirtualFree: 4
XMemAllocatePhysicalPages: 3
D3D12ConfigureVirtualMemoryX: 1
XMemMapPhysicalPagesScatter: 1

== D3D12ConfigureVirtualMemoryX ==
{'seq': 1, 'frame': 0, 'flags': '0x0', 'page_table_pages': 4, 'preserved_bytes': 0, 'lowest': '0x10000', 'highest': '0x7ffffffeffff', 'hresult': 0}

== XMemVirtualAlloc ==
{'seq': 2, 'frame': 0, 'base': None, 'size': 25769803776, 'kind': '0x20402000', 'flags': '0x21', 'protect': '0x4', 'at': '0x100000000'}
{'seq': 3, 'frame': 0, 'base': None, 'size': 25769803776, 'kind': '0x20402000', 'flags': '0x3', 'protect': '0x801', 'at': '0x700000000'}
{'seq': 4, 'frame': 0, 'base': None, 'size': 1228931072, 'kind': '0x20003000', 'flags': '0x183', 'protect': '0x22004', 'at': '0xd00000000'}
{'seq': 5, 'frame': 0, 'base': None, 'size': 2305818624, 'kind': '0x20003000', 'flags': '0x283', 'protect': '0x2404', 'at': '0xd49400000'}
{'seq': 6, 'frame': 0, 'base': None, 'size': 590348288, 'kind': '0x20003000', 'flags': '0x183', 'protect': '0x22004', 'at': '0xdd2c00000'}
{'seq': 7, 'frame': 0, 'base': None, 'size': 624951296, 'kind': '0x20003000', 'flags': '0x183', 'protect': '0x22004', 'at': '0xdf6000000'}
{'seq': 8, 'frame': 0, 'base': None, 'size': 20971520, 'kind': '0x20403000', 'flags': '0x181', 'protect': '0x4', 'at': '0xe1b400000'}
{'seq': 10, 'frame': 0, 'base': None, 'size': 65536, 'kind': '0x20401000', 'flags': '0x283', 'protect': '0x42404', 'at': '0xdd2b00000'}
{'seq': 11, 'frame': 0, 'base': None, 'size': 193986560, 'kind': '0x42000', 'flags': '0x7', 'protect': '0x1', 'at': '0x1e7a0000'}
{'seq': 16, 'frame': 0, 'base': '0x1e7a0000', 'size': 10485760, 'kind': '0x20406000', 'flags': '0x27', 'protect': '0x1004', 'at': '0x1e7a0000'}
{'seq': 17, 'frame': 0, 'base': '0x1f1a0000', 'size': 1048576, 'kind': '0x20406000', 'flags': '0x27', 'protect': '0x1404', 'at': '0x1f1a0000'}
{'seq': 18, 'frame': 0, 'base': '0x1f2a0000', 'size': 28311552, 'kind': '0x20406000', 'flags': '0x27', 'protect': '0x8404', 'at': '0x1f2a0000'}
{'seq': 19, 'frame': 0, 'base': '0x20da0000', 'size': 49283072, 'kind': '0x20406000', 'flags': '0x27', 'protect': '0x2404', 'at': '0x20da0000'}
{'seq': 20, 'frame': 0, 'base': '0x23ca0000', 'size': 104857600, 'kind': '0x20406000', 'flags': '0x27', 'protect': '0x2004', 'at': '0x23ca0000'}
{'seq': 34, 'frame': 0, 'base': None, 'size': 6538919936, 'kind': '0x20402000', 'flags': '0x23', 'protect': '0x2004', 'at': '0x1c00000000'}
{'seq': 38, 'frame': 1, 'base': None, 'size': 9175040, 'kind': '0x20003000', 'flags': '0x283', 'protect': '0x2004', 'at': '0xe1c800000'}
{'seq': 51, 'frame': 23, 'base': None, 'size': 13631488, 'kind': '0x20403000', 'flags': '0x181', 'protect': '0x4', 'at': '0xe1d0c0000'}
{'seq': 124, 'frame': 62, 'base': None, 'size': 33554432, 'kind': '0x20003000', 'flags': '0x283', 'protect': '0x2004', 'at': '0xe1de00000'}
{'seq': 126, 'frame': 89, 'base': None, 'size': 2368864256, 'kind': '0x20402000', 'flags': '0x23', 'protect': '0x2404', 'at': '0xe1fe00000'}

== XMemAllocatePhysicalPages ==
{'seq': 9, 'frame': 0, 'flags': '0x280'} pages: 11360 first: [1048576, 1048592] last: [1230304, 1230320]
{'seq': 21, 'frame': 0, 'flags': '0x280'} pages: 2960 first: [1230336, 1230352] last: [1277664, 1277680]
{'seq': 33, 'frame': 0, 'flags': '0x380'} pages: 99776 first: [1277696, 1277712] last: [2874080, 2874096]

== frees ==
XMemFree: 0
XMemFreePhysicalPages: 0
VirtualFree: 4
{'seq': 12, 'frame': 0, 'address': '0x1e7a0000', 'size': 10485760, 'kind': '0x8002', 'return': 1}
{'seq': 13, 'frame': 0, 'address': '0x1f1a0000', 'size': 1048576, 'kind': '0x8002', 'return': 1}
{'seq': 14, 'frame': 0, 'address': '0x1f2a0000', 'size': 28311552, 'kind': '0x8002', 'return': 1}
{'seq': 15, 'frame': 0, 'address': '0x20da0000', 'size': 49283072, 'kind': '0x8002', 'return': 1}

== single-page maps ==
count: 36146 frames: [(89, 36146)]
virtual set: 0xe1fe00000 .. 0xead110000 unique: 36146
call order ascending: False
set contiguous by 0x10000: True
virtual bytes: 2368864256 MiB: 2259.125
physical pages: unique 6345 range 1048576 .. 1150080 contiguous by 16: True
physical span MiB: 396.5625
page-number repeats: 29801
reuse distribution: {1: 1, 2: 507, 3: 415, 4: 759, 5: 1556, 6: 663, 7: 1130, 8: 938, 9: 214, 10: 32, 11: 128, 12: 2}

== mapping chunks of the unique-page count ==
chunk 0: 6345 maps, 6345 unique, same sequence as chunk 0: True
chunk 1: 6345 maps, 4256 unique, same sequence as chunk 0: False
chunk 2: 6345 maps, 4299 unique, same sequence as chunk 0: False
chunk 3: 6345 maps, 3887 unique, same sequence as chunk 0: False
chunk 4: 6345 maps, 5255 unique, same sequence as chunk 0: False
chunk 5: partial 4421 maps, 4421 unique

== scatter maps ==
count: 909 frame0: 1 nonzero entries: 75822 zero/unmap entries: 40793

== how to read this ==
- The file has 189,914 lines but 37,142 call records; the rest are other record kinds. The raw trace stays outside the repository.
- The JSON has a record-level `kind` and an XMem argument `kind`; a naive parser keeps the argument. This tool keys on the presence of `fn`.
- The 185 MB reservation is not the ring. It is the 32-bit graphics heap: 193,986,560 bytes at 0x1e7a0000, split into five placeholders (0x1e7a0000, 0x1f1a0000, 0x1f2a0000, 0x20da0000, 0x23ca0000). The earlier 0x34310000 observation is not this run.
- The sixth boot map is 99,776 pages at 0x1c00000000 (6.09 GiB), a separate GPU heap. None of the boot maps is the ring.
- The ring is the 2,366,864,256-byte reservation at 0xe1fe00000 (seq 126, frame 89). Its 36,146 single-page maps cover 0xe1fe00000..0xead110000 in set, but the call order is not ascending; replay must use trace order, not sorted order.
- The 2.26 GiB is virtual. The physical pool is 6,345 pages (1,048,576..1,150,080, 396.6 MiB), reused 29,801 times. That is the mechanism a pure streaming arena would not show.
- All 36,146 single-page maps are at frame 89; there are no further single-page maps and no XMemFreePhysicalPages calls. The trace shows a one-time setup, not a per-frame rotation.
- The 909 scatter calls (1 boot, 908 world; 75,822 non-zero entries and 40,793 zero/unmap entries) are a separate mapping path. They are not part of the 36,146-page count.
```

== still unknown ==
- Whether the 6,345-page pool is rewritten/read in a temporal cycle (a true ring) or is a static aliased pool. The XMem trace shows placement, not GPU reads/writes. A read/write or content trace is needed to distinguish.
- Whether a longer session wraps or frees; 5,790 frames did neither.
- Whether the base 0xe1fe00000 and the 6,345-page pool size are stable across runs. Both are allocator-chosen (base null), so the trace replay needs the recorded addresses as expected values.
