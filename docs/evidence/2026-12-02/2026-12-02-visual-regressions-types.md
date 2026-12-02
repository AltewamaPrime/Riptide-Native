command: python3 tools/visual-regressions.test.py
date: 2026-12-02
host: WSL Kali Linux; Python 3.14.7; no title, no GPU
result: the visual-regression validator now names non-string fields instead of raising TypeError; 37 unit tests pass and the current empty list validates.

## Before

A TOML array for `id` or `status` reached the duplicate-id dict / status set and raised
`TypeError: unhashable type: 'list'`. A list for `expected`/`actual` passed without
`--captures` and would crash in `os.path.join` with `--captures`.

## After

Every required field is type-checked before use. The malformed cases now return named
errors:

```text
id -> ["[['x']] id: expected a string, got list"]
expected -> ["['x'] expected: expected a string, got list"]
actual -> ["['x'] actual: expected a string, got dict"]
owner -> ["['x'] owner: expected a string, got list"]
status -> ["['x'] status: expected a string, got list"]
```

The `--captures` path skips existence checks for non-string paths instead of joining a
list or dict.

## Tests

```text
python3 tools/visual-regressions.test.py
Ran 37 tests in 0.004s
OK
```

The new cases cover non-string id, title, owner, status, expected/actual (with and without
captures) and a non-table entry. `python3 tools/visual-regressions.py` on the current
empty list prints `regressions: 0`, exit 0.

## Scope

`tools/visual-regressions.py` validation and its unit tests. No list format, CLI options
or capture data changed. No title, network or game data.
