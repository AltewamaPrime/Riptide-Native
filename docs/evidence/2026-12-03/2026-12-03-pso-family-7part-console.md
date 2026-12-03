# The 190-PSO family is one 7-part console container shape

> **Correction (run 105):** the family has no LLVM bitcode at all; its `DXIL`
> part carries an `XBCH` entry that inflates to native `FSSM`/GFX10. The
> `STAT`-vs-`PRIV` difference is real but not the cause. See
> [`2026-12-03-pso-family-native-fssm.md`](2026-12-03-pso-family-native-fssm.md).
> The "Next" section below is superseded.

**Run:** 102 (`RIPTIDE_SHADER_DUMP`), 2026-12-03.
**Command:**

```powershell
$env:RIPTIDE_SHADER_DUMP = %TEMP%\opencode\riptide-psodump-102
powershell -NoProfile -ExecutionPolicy Bypass -File tools\run-bounded.ps1 `
  -Exe C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe `
  -Cache %TEMP%\opencode\riptide-probe-102-psodump -RealDevice
```

Log: `%TEMP%\opencode\riptide-probe-102-psodump\stderr.log`.
Containers: `%TEMP%\opencode\riptide-psodump-102\<first-16-hash>.bin`
(local analysis only; not committed). No crash dump retained; no upload.

## First failed call

Call **#53**:

```text
root=0x16df8d21990  cs=0x22df9cda80  from=0x22df9cda80 (heap)
bytes=1264  blake3=40f2f9ed6d702c11  node_mask=1  hr=0x8007000e
```

The immediately preceding accepted call is **#52**:

```text
root=0x16d26711140  cs=0x7ff8f4421980  from=riptide-image-2d3fbea0ca5034e7.dll+0x91980
bytes=5284  blake3=162216b9cfd91aaf  node_mask=0  accepted (object)
```

`+0xf2cc4b` is not chased: it follows the PSO failures and is the Bink path-key
assert.

## Container parts

DXBC header, part list as dumped (pre-`prepare`):

```text
40f2f9ed (failed, 1264 B): SFI0 ISG1 OSG1 PSV0 HASH DXIL PRIV          (7 parts)
162216b9 (accepted, 5284 B): SFI0 ISG1 OSG1 PSV0 RTS0 STAT ILDN HASH DXIL (9 parts)
```

The failed `DXIL` part is the console header:

```text
40f2f9ed DXIL: 66 00 05 00 a7 00 00 00 "DXIL" 06 01 00 00 90 02 00 00 04 00 00 00 "XDAT" 03 00 00 00
162216b9 DXIL: 65 00 05 00 9a 02 00 00 "DXIL" 05 01 00 00 70 00 00 00 f0 07 00 00 "XDAT" 05 00 00 00
162216b9 STAT: 65 00 05 00 f8 01 00 00 "DXIL" 05 01 00 00 10 00 00 00 c8 07 00 00 42 43 c0 de 21 0c ...
```

The accepted container carries the PC DXIL bitcode (`42 43 C0 DE 21 0C`) in its
`STAT` part; the failed container has no `STAT`/`RTS0`/`ILDN` and keeps a
console `PRIV` part instead.

## `riptide-verify`

```text
$ cargo run -q -p riptide-verify -- %TEMP%\opencode\riptide-psodump-102\40f2f9ed6d702c11.bin
SizeInUint32Mismatch: The DXIL header SizeInUint32 is 167, but a 4 B bitcode requires 7 words.
BitcodeMagic: The DXIL bitcode must start with 42 43 C0 DE.
```

The same command on the accepted #52 **original** also reports a console header
mismatch (666 words vs 2032 B). `prepare` logs no rebuild for #52: the accepted
module came from the lowered image and is already the PC-shaped container. The
failed family is not rebuilt (`SHADER-REBUILD` count is 3: the 49th–51st only;
`SHADER-PREPARE` errors 0; `SHADER-CONSOLE-ONLY` 0), so the console container is
submitted and the host rejects it.

## Grouping all failures

Run 102: 53 created, 209 failed. Grouped by the DXBC part signature and HRESULT:

```text
190x hr=0x80070057  parts=(SFI0,ISG1,OSG1,PSV0,HASH,DXIL,PRIV)  size 780..69384
 19x hr=0x8007000e  parts=(SFI0,ISG1,OSG1,PSV0,HASH,DXIL,PRIV)  size 572..64128
```

There is **one family by shape**, not one repeated container: 209 unique hashes,
192 unique sizes, all the same 7-part console layout, all `node_mask=1`, all from
the Bink/heap buffer (call #53 onward). The run-101 count (191) is the same
family at a different point.

The OOM entries are **separate**: the same 7-part shape at sizes 572..64128,
including the first call #53 (1264 B) and two large modules (61108, 64128 B).
They are not a different container family; they are the same shape failing with
`E_OUTOFMEMORY`, likely host compile/resource pressure. Do not conflate them with
the `E_INVALIDARG` family.

## Next

Superseded by run 105: the family is native `FSSM`/GFX10, not console DXIL, so
it needs the native shader front end and DXIL emitter, not a container rebuild.
See [`2026-12-03-pso-family-native-fssm.md`](2026-12-03-pso-family-native-fssm.md).

## Open records

- Colour twin for a UAV write to a depth target.
- Placed-resource contents unfilled until first use.
- `#344 pitch_texels` queued.
