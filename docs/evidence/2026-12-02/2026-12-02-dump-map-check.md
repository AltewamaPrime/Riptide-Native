command: PowerShell read of C:\Users\Nix\Desktop\VIctory-research\dumps\2026-12-02 (pages.txt + arena-3.bin + arena-0.bin); this file records the script output
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, PowerShell 5.1.26100.9818
result: pages.txt line classes and three known address mappings reproduce rt-m0-gate.md; headers match the documented marks/version/element counts.

```text
pages.txt lines: 46514
  page: 36025
  built: 8712
  packed: 1772
  walked: 4
  frame: 1

Known page mappings (page -> arena offset), from pages.txt:
  0xcc7b80000 -> 0xcc7b80000 3 0x1030000
  0xdb4fa0000 -> 0xdb4fa0000 0 0x0
  0x7766d0000 -> 0x7766d0000 0 0x1420000
  (0x7766df900 is an address inside page 0x7766d0000, so it resolves through that page.)

Headers (little-endian dwords 0..15 of the 64-byte header):
  0xcc7b80100 -> arena-3.bin + 0x1030100
    dwords: 80020006 0000015e 5a26384c 000000c0 c14ce400 bf450000 be198000 3f2ee010 3f2fc000 40bea401 00003300 00000000 00000aec 00000300 fffffd40 808c8f8b
    version=6 marks=0x8002 dword1=350 (total nodes=351) elements=192 box_offset=0x3300 root=0xaec element_offset=0x300
  0xdb4fa0000 -> arena-0.bin + 0x0
    dwords: 00000006 00003517 00000000 0000102a ff7fffff ff7fffff ff7fffff 7f7fffff 7f7fffff 7f7fffff 00098a00 00000000 0001a8b5 00017500 00000040 007f7f7f
    version=6 marks=0x0000 dword1=13591 (total nodes=13592) elements=4138 box_offset=0x98a00 root=0x1a8b5 element_offset=0x17500
  0x7766df900 -> arena-0.bin + 0x142f900
    dwords: 81020006 0000001a 1f8c6d85 00000010 bf000001 bf000001 00000000 3f000001 3f000001 3e198001 00000500 00000000 000000cc 00000100 00000040 80918f8f
    version=6 marks=0x8102 dword1=26 (total nodes=27) elements=16 box_offset=0x500 root=0xcc element_offset=0x100
```

Note on dword1: it counts nodes after the 64-byte header. Total bytes = (dword1 + 1) * 64. For 0xcc7b80100, (350 + 1) * 64 = 22,464 B, which is the gate report's 351 nodes. For 0xdb4fa0000, (13,591 + 1) * 64 = 869,888 B, the gate report's 13,592 nodes.
Interpretation: the page directory is the authority; a 64 KiB title page maps to one arena file and byte offset. The three headers match the gate report, including the still-packed mark 0x8102 on 0x7766df900.
