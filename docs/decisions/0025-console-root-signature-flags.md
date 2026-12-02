# 0025: Drop the console root-signature flags before the host serializer

- Status: accepted 2026-12-02
- Related: #51 (closed), #44 (builder, not ours), #57, run 87

## Context

Run 87's fatal throw is `D3D12SerializeVersionedRootSignature` returning
`E_INVALIDARG` (`0x80070057`) in `XboxBvhBuilder.dll`. The title imports the function
from console `d3d12_xs.dll`; the loader bound it straight to the host PC `d3d12.dll`
export, so the host saw the console description unchanged.

The translator's `foxhound-polish/crates/victory-gpu/src/root.rs` serializes the same way
but first calls `without_console_flags`:

```rust
const CONSOLE_FLAGS: u32 = 0xff00_0000;
// The console's own flags (bit 24 and up) are dropped first.
flags: desc.flags & !CONSOLE_FLAGS
```

The rest of the description is laid out exactly as on PC (`VersionedDesc { version,
desc }`, union at offset 8, flags at offset 40).

## Decision

Our `d3d12_xs.dll` HLE exports `D3D12SerializeVersionedRootSignature`. It copies the
48-byte versioned header, drops bits 24-31 of `Flags`, logs the original and masked
values, and forwards the copy to the host export. The title's description is not
modified.

## Consequences

- The console-only flags no longer reach the host serializer; standard flags (bits 0-23)
  pass through unchanged.
- The `HOST_ALIASES` entry for this symbol is removed; the HLE export is the single path.
- An unreadable description returns `E_INVALIDARG` instead of faulting.
- The description builder (#44) is not touched; this only translates the console field at
  the serializer boundary.
