# 0024: Refuse the breakpad upload host and stop retaining its minidumps

- Status: accepted (2026-12-02, urgent)
- Related: #51 (closed), #57, run 87

## Context

The title's breakpad crash handler writes a ~21.8 MB minidump to
`<cache>\temp\<guid>.dmp` on every fatal throw and uploads it to
`https://submit.backtrace.io/paradise/<token>/minidump`.

Run 87 logged the upload: payload **21,826,192** bytes, **HTTP 200**. The dump on disk
is **21,821,166** bytes. The maintainer found **80+** such dumps across the
`riptide-live-8..87`, `det*` and `pre-e679*` caches and deleted the older ones, so the
upload ran on every run that reached the throw, not once.

The title imports the WinHTTP set from `WINHTTP.dll` (`WinHttpConnect`, `WinHttpOpen`,
`WinHttpOpenRequest`, `WinHttpSendRequest`, `WinHttpReceiveResponse`, `WinHttpReadData`,
...). The breakpad log names `http_upload.cc` and `WinHttpReadData()`.

## Decision

1. Replace exactly one import, `WINHTTP.dll!WinHttpConnect`, with a stub that refuses the
   exact host `submit.backtrace.io` (case-insensitive, trailing dot ignored). It returns
   null and sets `ERROR_WINHTTP_NAME_NOT_RESOLVED` (12007), logging
   `NET-REFUSE api=WinHttpConnect host=... count=N`. Every other host is forwarded to the
   host `WinHttpConnect`; no other WinHTTP call, socket, or DNS path changes.
2. The launcher (`tools/run-bounded.ps1`) counts and deletes `*.dmp` and `*.crash.log`
   from the run cache's `temp` directory after the process ends, logging
   `DUMPS removed=N bytes=N`. `-KeepDump` keeps them for a deliberate offline analysis.

## Why `WinHttpConnect`

It is the narrowest point that sees the server name before a request exists. A refusal
there means the dump never leaves, and a null handle is a failure breakpad already
handles.

## Consequences

- Normal host networking is untouched: only one import and one host name are affected.
- The dump is not retained by default. Run 87's existing dump is kept for the
  root-signature analysis and is not touched by the launcher.
- If a title resolves `WinHttpConnect` dynamically (`GetProcAddress` from the real
  `winhttp.dll`), the IAT stub is bypassed; the fallback is to stop at the throw or run
  offline. The title's import table shows a static IAT import.
