command: python3 tools/tls-boundary-check.py --binary '/mnt/c/Users/Usuario/Desktop/GTA 6 PC/GTA6.Xbox.v1.0.2.1/game_scarlett_master.exe'
date: 2026-12-03
host: WSL/Linux; objdump; user-supplied title read-only; binary not in repo; no GPU
result: hits=53246, text=0x5f3f966, vma=0x140001000; all 53,246 exact 9-byte TLS load matches are instruction starts among 26,674,180 decoded instructions. The binary SHA-256 is e95020b2fa4a721db3df59fdecf75621730ac559d8835252f6c3b658d5a08993 (120,181,760 bytes).

# TLS pattern disassembly boundary proof (#466)

The rewriter scans `.text` for the exact `65 REX 8B ModRM 25 58 00 00 00`
sequence. `tools/tls-boundary-check.py` reproduces the scan, streams the
`objdump -d -j .text --no-show-raw-insn` addresses, and requires every hit to
equal a decoded instruction address.

```text
hits=53246 text=0x5f3f966 vma=0x140001000
OK all 53246 hits are instruction starts; instructions=26674180
```

No title bytes are stored or committed. The binary path is user-supplied and
outside the checkout. The rewriter comment now points at this proof and says a
future image with a non-start hit needs a boundary decoder instead of a wider
byte match.
