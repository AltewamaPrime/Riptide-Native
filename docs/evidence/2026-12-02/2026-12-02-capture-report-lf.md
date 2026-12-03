command: python3 tools/capture-report.test.py && python3 tools/capture-report.py --dir /tmp
date: 2026-12-03
host: WSL Kali Linux; Python 3 stdlib; Windows behavior verified by the native CI job
result: capture-report now pins stdout to LF; its summary remains unchanged on Unix and the Windows frame_compare_cli comparison no longer sees CRLF.

# LF output for capture-report (#335)

Python's text-mode stdout translates `\n` to `\r\n` on Windows. The
`riptide-render` PNG test compares the capture-report summary byte-for-byte with LF and
failed on native Windows.

`tools/capture-report.py` now calls `sys.stdout.reconfigure(newline="\n")` before
printing when supported. The content is unchanged; Unix and Windows both emit LF.

```text
python3 tools/capture-report.test.py
Ran 10 tests ... OK

python3 tools/capture-report.py --dir /tmp
compared: 0
exact: 0
within threshold: 0
over threshold: 0
missing: 0
```

The Windows CI job `frame_compare_cli` is the platform gate. No report logic, list
parsing or test expectation changed.
