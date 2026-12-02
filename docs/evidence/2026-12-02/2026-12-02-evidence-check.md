command: powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\evidence-check.ps1
date: 2026-12-02
host: WSL Kali Linux invoking Windows PowerShell 5.1.26100.8115; repo at \\wsl.localhost\kali-linux\home\alt\proyectos\riptideNative
result: default compatibility mode reports 0 missing across 49 evidence files; -Strict reports 43 files with existing format drift; the self-test proves the missing item lines and exit codes.

## Default

`powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\evidence-check.ps1`

```text
checked 49 evidence files in compatibility mode; 0 missing
exit 0
```

## Strict

`powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\evidence-check.ps1 -Strict`

```text
2026-12-02/2026-12-02-creation-av-determinism.md: missing command
2026-12-02/2026-12-02-dstorage-queue.md: missing command
2026-12-02/2026-12-02-dstorage-queue.md: missing result
2026-12-02/2026-12-02-dump-map-check.md: missing command
2026-12-02/2026-12-02-exe-import-census.md: missing command
2026-12-02/2026-12-02-hle-ordinals.md: missing command
2026-12-02/2026-12-02-loader-bind-only.md: missing command
2026-12-02/2026-12-02-loader-live-1.md: missing command
2026-12-02/2026-12-02-loader-live-10.md: missing command
2026-12-02/2026-12-02-loader-live-11.md: missing command
2026-12-02/2026-12-02-loader-live-12.md: missing command
2026-12-02/2026-12-02-loader-live-13.md: missing command
2026-12-02/2026-12-02-loader-live-14.md: missing command
2026-12-02/2026-12-02-loader-live-15.md: missing command
2026-12-02/2026-12-02-loader-live-16.md: missing command
2026-12-02/2026-12-02-loader-live-17.md: missing command
2026-12-02/2026-12-02-loader-live-18.md: missing command
2026-12-02/2026-12-02-loader-live-18.md: missing result
2026-12-02/2026-12-02-loader-live-19.md: missing command
2026-12-02/2026-12-02-loader-live-19.md: missing result
2026-12-02/2026-12-02-loader-live-2.md: missing command
2026-12-02/2026-12-02-loader-live-22.md: missing command
2026-12-02/2026-12-02-loader-live-22.md: missing result
2026-12-02/2026-12-02-loader-live-29.md: missing command
2026-12-02/2026-12-02-loader-live-29.md: missing result
2026-12-02/2026-12-02-loader-live-3.md: missing command
2026-12-02/2026-12-02-loader-live-35.md: missing command
2026-12-02/2026-12-02-loader-live-4.md: missing command
2026-12-02/2026-12-02-loader-live-44.md: missing command
2026-12-02/2026-12-02-loader-live-44.md: missing result
2026-12-02/2026-12-02-loader-live-47.md: missing command
2026-12-02/2026-12-02-loader-live-47.md: missing result
2026-12-02/2026-12-02-loader-live-48.md: missing command
2026-12-02/2026-12-02-loader-live-48.md: missing result
2026-12-02/2026-12-02-loader-live-5.md: missing command
2026-12-02/2026-12-02-loader-live-51.md: missing command
2026-12-02/2026-12-02-loader-live-51.md: missing result
2026-12-02/2026-12-02-loader-live-6.md: missing command
2026-12-02/2026-12-02-loader-live-7.md: missing command
2026-12-02/2026-12-02-loader-live-8.md: missing command
2026-12-02/2026-12-02-loader-live-9.md: missing command
2026-12-02/2026-12-02-loader-prepare.md: missing command
2026-12-02/2026-12-02-loader-report-0.md: missing command
2026-12-02/2026-12-02-loader-run16-blocked.md: missing command
2026-12-02/2026-12-02-page-directory-verify.md: missing command
2026-12-02/2026-12-02-pool-probe.md: missing command
2026-12-02/2026-12-02-riptide-mem-tests.md: missing command
2026-12-02/2026-12-02-slot41-command-signature.md: missing command
2026-12-02/2026-12-02-slot41-command-signature.md: missing result
2026-12-02/2026-12-02-trace-static.md: missing command
2026-12-02/2026-12-02-trace-static.md: missing result
2026-12-02/2026-12-02-translator-replay-detiling.md: missing command
2026-12-02/2026-12-02-translator-shader-compile.md: missing command
2026-12-02/2026-12-02-xmem-trace-analysis.md: missing command
checked 49 evidence files in strict mode; 43 missing
exit 1
```

## Self-test

`powershell.exe -NoProfile -ExecutionPolicy Bypass -File tools\evidence-check.tests.ps1`

```text
PASS valid file in default and strict mode
PASS inline command passes compatibility and fails strict
PASS README.md is skipped
PASS missing command, result and date are named and exit 1
PASS missing directory exits 2
PASS evidence-check self-test
exit 0
```

## Interpretation

The default mode accepts the evidence forms this repository already uses: a date in
the path, heading or a `Date:` line; a `Command:` line, a non-empty fenced block or an
inline command; and a `Result:` line, a Result/First failure/Conclusion heading, a
`result ->` value line, or an explicit success token. That is why the current tree is
zero missing without rewriting historical evidence.

`-Strict` enforces the `docs/evidence/README.md` header plus a fenced block. Its output
is the existing format drift, listed by file and missing item; it is the path to the
literal contract, not a failure of the default check.
