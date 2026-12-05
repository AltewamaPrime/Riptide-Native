command: & 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/dxil-validate.tests.ps1; powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\dxil-validate.tests.ps1
date: 2026-12-04
host: Windows 11 Pro 10.0.26200 (build 26200); PowerShell 7.6.2 and Windows PowerShell 5.1.26100.8115; no DXC; no network
result: Both hosts exit 0; the self-test extracts a synthetic DXC archive, asserts the named missing dxil.dll error, and exercises the RIPTIDE_DXC_SHA256 override.
title: Windows DXIL archive extraction self-test (#743, claim #799)

# Windows DXIL archive extraction self-test (#743, claim #799)

`tools/dxil-validate.ps1` now reads `RIPTIDE_DXC_SHA256` before falling back to
the pinned `c3a3a2ae...f113` checksum. The production default is unchanged.

`tools/dxil-validate.tests.ps1` builds synthetic archives in a temp cache with
literal `bin\x64\...` entry names:

- Missing `dxil.dll`: the zip holds only `dxv.exe` and `dxcompiler.dll`. With the
  override set to the zip's hash, extraction exits 2 with
  `Cannot find dxil.dll in dxc_2026_11_26.zip`, and the validator is never launched.
- Full archive: the override accepts the synthetic zip. Extraction writes all three
  entries plus the unchanged `input.dxil` copy. A shadowed `Start-Process` checks
  every staged file byte for byte and returns exit 0, so no DXC binary runs.
- The existing checksum gate still rejects placeholder bytes with exit 2.

`Invoke-WebRequest` stays shadowed by a recorder that fails the test if called.
The test writes only under `%TEMP%`; no cache, game data, or DXC release is added
to the repository.

```text
$ & 'C:\...\pwsh.exe' -NoProfile -File tools/dxil-validate.tests.ps1
PASS missing dxil.dll named error: dxil-validate: Cannot find dxil.dll in dxc_2026_11_26.zip
PASS synthetic archive extraction
DXIL validator prerequisite gates passed.
exit=0
```

The same test under Windows PowerShell 5.1:

```text
$ powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\dxil-validate.tests.ps1
PASS missing dxil.dll named error: dxil-validate: Cannot find dxil.dll in dxc_2026_11_26.zip
PASS synthetic archive extraction
DXIL validator prerequisite gates passed.
exit=0
```
