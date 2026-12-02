command: python3 tools/visual-regressions.test.py
date: 2026-12-02
host: WSL Kali Linux; Python 3.14.7; no title, no GPU
result: empty id/title/expected/actual are now named errors; 41 unit tests pass; an empty capture path no longer resolves to the captures root and passes.

## Before

With the captures root present, `expected = ""` joined to the root directory and
`os.path.exists` returned true, so the entry passed. Empty `id` and `title` also passed.

## After

```text
id -> ["[''] id: must not be empty"]
title -> ["['x'] title: must not be empty"]
expected -> ["['x'] expected: must not be empty"]
actual -> ["['x'] actual: must not be empty"]
```

Empty/whitespace-only paths are skipped before the path-safety and existence checks; two
empty ids are not counted as duplicates (each gets the empty-id error).

## Tests

```text
python3 tools/visual-regressions.test.py
Ran 41 tests in 0.005s
OK
```

`python3 tools/visual-regressions.py` on the current empty list prints `regressions: 0`,
exit 0.

## Scope

`tools/visual-regressions.py` validation and its unit tests. No list format, capture data
or CLI option changed. No title, network or game data.
