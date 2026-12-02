# Console DXIL pre-pass: the 49th shader is `xbox.TypedLoad.i32` (2026-12-02, #66)

The 49th compute shader is not a broken bitstream. It is a valid `dxil-ms-xb2`
DXIL module with one console-only intrinsic the host has not accepted before:
**`xbox.TypedLoad.i32`**, called twice. The pre-pass now fails it by name before
the host sees it, so the host LLVM no longer aborts.

## Extracted blob (not committed)

`XboxBvhBuilder.dll+0x2c1b0`, 38,248 bytes, `DXBC`, blake3 `5e68767498c57eb6`.
It was extracted to `%TEMP%\opencode\shader-49.bin`; it is title-derived and is
not in the repository.

The container is ordinary: 9 DXBC parts, a `DXIL` part with the console XDAT
layout (prefix `XDAT`, bitcode offset `0x70`, 24,804 bytes of LLVM bitcode at
`BC C0 DE`, trailer `xbop`/`XBCH`), exactly as `victory-shader/src/dxil.rs:78-133`
and `native.rs` describe. The native GFX10 compute record is 36,096 code bytes,
flags `0x300000`.

## Classification

LLVM 15 parses the bitcode and shows a valid module:

- target `dxil-ms-xb2`, shader model `cs 6.5`;
- metadata `!dx.version`, `!dx.valver`, `!dx.shaderModel`, `!dx.resources`,
  `!dx.entryPoints` are all present;
- the `xbox.*` function set is the difference, not the container.

Across the 49 shaders the title created (run 92 calls #00..#47 were accepted,
#48 failed), the union of accepted `xbox.*` names is the allow list in
`hle/shader.rs`. The failing shader's set is:

| intrinsic | calls in #48 | seen in an accepted shader |
| --- | ---: | --- |
| `xbox.TypedLoad.i32` | 2 | **no** |
| `xbox.V_ALIGNBYTE_B32` | 44 | yes |
| `xbox.global_load_dword_with_cache` | many | yes |
| `xbox.global_load_dwordx2_with_cache` | 64 | yes |
| `xbox.global_load_dwordx3_with_cache` | many | yes |
| `xbox.global_load_dwordx4_with_cache` | 4 | yes |

So the only console-only name outside the host-accepted set is
`xbox.TypedLoad.i32`. The other 29 `xbox.*` intrinsics (including
`V_ALIGNBYTE_B32` and the x2/x4 cached loads) are proven host-accepted by the 48
successful PSOs and must not be translated.

The function names are **char6-encoded** in the bitcode, so a raw ASCII scan
finds nothing. `hle/shader.rs` scans the 6-bit encoding for the `xbox.` prefix
and decodes the following name.

## Pre-pass

`riptide_loader::hle::shader::pre_pass(bitcode)`:

- returns `Ok` when every decoded `xbox.*` name starts with an allow-listed name;
- returns `Err(ConsoleOnly { intrinsic })` for a deny-listed name
  (`xbox.TypedLoad.i32`) or any name outside the allow list.

`create_compute_pipeline_state_x` calls it after decoding the console desc and
before the host call. On `Err` it logs `SHADER-CONSOLE-ONLY` with the blob
identity and returns `E_NOTIMPL`; the host never receives the bitcode.

Unit tests cover the deny-listed intrinsic, every allow-listed name, the
`xbox.compiler.options` metadata kind, a blob with no console names, and an
unknown `xbox.*` name.

## Run 93

```text
D3D12-PSO compute object=... (48 of them)
SHADER-CONSOLE-ONLY intrinsic="xbox.TypedLoad.i32"
  root=0x... cs=0x... from=riptide-image-2d3fbea0ca5034e7.dll+0x2c1b0
  bytes=38248 magic=[44, 58, 42, 43] blake3=5e68767498c57eb6 -> E_NOTIMPL
CPP-THROW scalar=0x80004001
NET-REFUSE api=WinHttpConnect host="submit.backtrace.io" count=1
DUMPS removed=1 bytes=21767633 crash_logs=1
```

No `Invalid record` and no `Program aborted`; the host LLVM path is never
reached. The title throws `E_NOTIMPL` and breakpad runs, but the upload is
refused and the dump deleted. 48 real PSOs, **0 draws**.

## Port scope

One console-only intrinsic, **2 call sites**, in one shader; the other 29
`xbox.*` names are host-accepted. The next slice is either a targeted lowering
of `xbox.TypedLoad.i32` to a standard DXIL load or the `victory-shader` GFX10
path (native compute code 36,096 bytes, wave64 flags). This is not a whole
front end; do not translate the 29 accepted intrinsics.
