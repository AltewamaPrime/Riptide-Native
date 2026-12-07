command: cargo run --release -p riptide-pe --example report -- "C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe"
date: 2026-12-02
host: DESKTOP-BIA77HV, Windows Microsoft Windows NT 10.0.26200.0, rustc 1.98.1
result: parse ok: 10 sections, 68 import modules / 587 symbols, 0 delay imports, 1 export (__XMemAllocationHooks__ at RVA 0x6844380), 2 TLS callbacks, relocations/exception/load-config present. First line: 8 ours / 56 host / 4 title / 0 stub; GameInput is ours (#1); 24 ordinals. Title DLLs are real PE modules, not shims. Actual binding is not attempted in this report.

```text
== report ==
summary: parse ok; 8 ours / 56 host / 4 title / 0 stub; symbols 38 / 477 / 72 / 0; 24 ordinals; GameInput is ours (#1)
== parsed ==
file: C:\Users\Nix\Desktop\gta6\GTA6.Xbox.v1.0.2.1\game_scarlett_master.exe
machine: 0x8664
image_base: 0x140000000
entry_rva: 0x56a1ec8
entry_file_offset: 0x56a12c8
size_of_image: 0xb06d000
characteristics: 0x0022 (dll: false)
subsystem: windows-gui (0x2)
dll_characteristics: 0x8160
stack_reserve: 0x100000
stack_commit: 0x1000
sections: 10
imports: 68 modules, 587 symbols
delay_imports: 0 modules
exports: 1
  export: __XMemAllocationHooks__ ordinal 1 rva 0x6844380
tls: 2 callbacks at ["0x55dd4f4", "0x55e2ebc"]
relocations: true
exception_table: true
load_config: true
codeview: Some("X:/americas/src/sub_story/game/vs_project/Gaming.Xbox.Scarlett.x64/Build/master/game_scarlett_master.pdb")

== bound (dry-run classification; no IAT writes) ==
  ours  AcpHal.dll: 9
  ours  GameInput.dll: 1
  ours  XCRDAPI.dll: 1
  ours  chad.dll: 5
  ours  d3d12_xs.dll: 3
  ours  xapu.dll: 5
  ours  xg_xs.dll: 2
  ours  xmem.dll: 12
  host  ADVAPI32.dll: 3
  host  MFPlat.DLL: 6
  host  MFReadWrite.dll: 1
  host  MSVCP140.dll: 113
  host  VCRUNTIME140.dll: 23
  host  VCRUNTIME140_1.dll: 1
  host  WINHTTP.dll: 15
  host  WS2_32.dll: 25
  host  api-ms-win-core-com-l1-1-0.dll: 7
  host  api-ms-win-core-datetime-l1-1-1.dll: 2
  host  api-ms-win-core-debug-l1-1-0.dll: 2
  host  api-ms-win-core-errorhandling-l1-1-0.dll: 3
  host  api-ms-win-core-file-l1-1-0.dll: 22
  host  api-ms-win-core-file-l2-1-0.dll: 1
  host  api-ms-win-core-handle-l1-1-0.dll: 1
  host  api-ms-win-core-heap-l2-1-0.dll: 1
  host  api-ms-win-core-interlocked-l1-1-0.dll: 1
  host  api-ms-win-core-libraryloader-l1-2-0.dll: 8
  host  api-ms-win-core-libraryloader-l1-2-1.dll: 1
  host  api-ms-win-core-localization-l1-2-0.dll: 3
  host  api-ms-win-core-localization-l1-2-3.dll: 1
  host  api-ms-win-core-memory-l1-1-0.dll: 3
  host  api-ms-win-core-namedpipe-l1-1-0.dll: 2
  host  api-ms-win-core-processenvironment-l1-1-0.dll: 1
  host  api-ms-win-core-processthreads-l1-1-0.dll: 12
  host  api-ms-win-core-processthreads-l1-1-1.dll: 2
  host  api-ms-win-core-processthreads-l1-1-2.dll: 1
  host  api-ms-win-core-processtopology-l1-1-0.dll: 2
  host  api-ms-win-core-profile-l1-1-0.dll: 2
  host  api-ms-win-core-psm-appnotify-l1-1-0.dll: 2
  host  api-ms-win-core-psm-appnotify-l1-1-1.dll: 2
  host  api-ms-win-core-rtlsupport-l1-1-0.dll: 3
  host  api-ms-win-core-string-l1-1-0.dll: 2
  host  api-ms-win-core-string-obsolete-l1-1-0.dll: 1
  host  api-ms-win-core-synch-l1-1-0.dll: 17
  host  api-ms-win-core-synch-l1-2-0.dll: 1
  host  api-ms-win-core-synch-l1-2-1.dll: 2
  host  api-ms-win-core-sysinfo-l1-1-0.dll: 6
  host  api-ms-win-core-sysinfo-l1-2-0.dll: 1
  host  api-ms-win-core-timezone-l1-1-0.dll: 2
  host  api-ms-win-core-windowserrorreporting-l1-1-0.dll: 1
  host  api-ms-win-crt-convert-l1-1-0.dll: 12
  host  api-ms-win-crt-filesystem-l1-1-0.dll: 4
  host  api-ms-win-crt-heap-l1-1-0.dll: 5
  host  api-ms-win-crt-locale-l1-1-0.dll: 2
  host  api-ms-win-crt-math-l1-1-0.dll: 41
  host  api-ms-win-crt-runtime-l1-1-0.dll: 25
  host  api-ms-win-crt-stdio-l1-1-0.dll: 29
  host  api-ms-win-crt-string-l1-1-0.dll: 31
  host  api-ms-win-crt-time-l1-1-0.dll: 9
  host  api-ms-win-crt-utility-l1-1-0.dll: 4
  host  bcrypt.dll: 3
  host  ext-ms-win-rtcore-ntuser-message-ansi-l1-1-0.dll: 2
  host  ext-ms-win-rtcore-ntuser-message-l1-1-0.dll: 1
  host  ext-ms-win-rtcore-ntuser-window-ansi-l1-1-0.dll: 3
  host  ext-ms-win-rtcore-ntuser-window-l1-1-0.dll: 1
  title Bink2Scarlett.dll: 23
  title XboxBvhBuilder.dll: 7
  title amd_fidelityfx_loader_xbox.dll: 4
  title libHttpClient.GDK.dll: 38
  ours: 8 modules, 38 symbols
  host: 56 modules, 477 symbols
  title: 4 modules, 72 symbols
  stub: 0 modules, 0 symbols
  note: title DLLs are mapped as real PE modules from the user's folder; no shim.

== failed / needs attention ==
  parse: ok
  binding: not attempted (riptide-loader not built; the table above is a dry-run classification)
  ordinal import: WS2_32.dll!#111
  ordinal import: WS2_32.dll!#115
  ordinal import: WS2_32.dll!#151
  ordinal import: WS2_32.dll!#1
  ordinal import: WS2_32.dll!#2
  ordinal import: WS2_32.dll!#3
  ordinal import: WS2_32.dll!#4
  ordinal import: WS2_32.dll!#52
  ordinal import: WS2_32.dll!#57
  ordinal import: WS2_32.dll!#6
  ordinal import: WS2_32.dll!#7
  ordinal import: WS2_32.dll!#9
  ordinal import: WS2_32.dll!#11
  ordinal import: WS2_32.dll!#10
  ordinal import: WS2_32.dll!#13
  ordinal import: WS2_32.dll!#16
  ordinal import: WS2_32.dll!#17
  ordinal import: WS2_32.dll!#18
  ordinal import: WS2_32.dll!#19
  ordinal import: WS2_32.dll!#20
  ordinal import: WS2_32.dll!#21
  ordinal import: WS2_32.dll!#22
  ordinal import: WS2_32.dll!#23
  ordinal import: GameInput.dll!#1

needs attention: 24
```

== note ==
This is the parse half of the first loader report. "bound" is a dry-run classification, not an IAT write. The next step is riptide-loader (prepare, map, bind, TLS redirect, entry); prepare() is now ported and tested separately (2026-12-02-loader-prepare.md). The live report follows docs/BOOT_REPORT.md, failure first. The title was not launched.
