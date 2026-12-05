command: python tools/claim-conflicts.test.py
date: 2026-12-05
host: Windows 11 Pro; Python 3.14.5; PowerShell 7.6.2; no GPU; no title
result: Fenced and inline closing examples are ignored, an unterminated fence does not leak, and a full issue URL closes only for the audited repository; 35 offline tests and the tool coverage gate pass.
title: Match GitHub's closing-reference grammar in claim-conflicts (#965, claim #971)

# 2026-12-05: match GitHub's closing-reference grammar in claim-conflicts (#965, claim #971)

The parser scanned the raw body with `CLOSING_RE`, so `Closes #950` inside a
fenced block or inline code span became a row, and a real closing reference
written as a full issue URL printed `NO-CLOSE`. Both are GitHub-visible
closures that the audit either invented or missed.

## Change

- `parse_closing_references` now pre-parses the body. `_strip_fenced_code`
  removes backtick and tilde fences, follows blockquote depth so a fence ends
  with its blockquote, and removes an unterminated fence to the end of its
  container. A removed fence leaves a blank line, so text before and after it
  cannot become one paragraph. `_strip_inline_code` removes exact-length
  backtick spans per paragraph: a span can cross a line but not a blank line,
  so an unmatched backtick cannot pair with one in a later paragraph.
- `CLOSING_RE` accepts `https://github.com/owner/repo/issues/N`.
  `parse_closing_issues` keeps dropping references whose repository differs
  from the audited one, and still deduplicates issue numbers.
- Row text and the CONFLICT/OK verdict are unchanged. The existing fixtures
  are unchanged.

## Offline self-test

The fourteen new cases were added before the final code. Ten were watched
fail before their handling: fenced, inline, unterminated fence, fenced example
plus a real reference, tilde fence and the full URL in the first pass; the
paragraph-scoping case in a second pass; and the blockquote fence, the
blockquote container edge and the fence paragraph boundary in a third. The
other four pin behavior that now guards the new branches: another repository's
URL is dropped, a URL inside inline code is ignored, the URL plus short form of
the same issue deduplicates to one number, and an inline span spanning lines
within a paragraph is still stripped.

Command:

```powershell
python tools/claim-conflicts.test.py
```

```text
...................................
----------------------------------------------------------------------
Ran 35 tests in 0.003s

OK
```

Result: exit 0. The new cases assert `()` for a fenced reference, an inline
reference, a tilde fence, a blockquote fence, another repository's URL and a
URL inside inline code; `(957,)` for an unterminated fence, for a fenced
example followed by a real `Closes #957`, when unmatched backticks sit in
separate paragraphs, when a blockquote fence loses its container, and when a
fence separates two paragraphs; `(950,)` for
`Closes https://github.com/Nixitov/Riptide-Native/issues/950`; `(12,)` when
that URL form and `Fixes #12` name the same issue; and `()` for an inline
span that crosses a line inside one paragraph.

## Tool coverage

Command:

```powershell
python tools/tool-coverage.test.py
```

Relevant excerpt (the full run names all 34 tools):

```text
tool-coverage: checking 34 tool script(s) in tools/
COVERED  claim-conflicts.py -> claim-conflicts.test.py
tool-coverage: running 27 Python test file(s)
PASS     claim-conflicts.test.py: 35 test(s) in 0.14s
tool-coverage: 34 tool(s): 31 covered, 3 allowlisted; 26 Python test file(s) ran, 26 reported at least one test, 0 known Windows-only failure(s), 0 failure(s)
```

Result: exit 0.

## Evidence gates

Command:

```powershell
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-index.ps1 -Check -Strict
& 'C:\vcpkg\downloads\tools\powershell-core-7.6.2-windows\pwsh.exe' -NoProfile -File tools/evidence-check.ps1 -Changed upstream/master -Strict
```

```text
docs/evidence/INDEX.md is up to date
checked 1 evidence files in strict mode (changed since upstream/master); 0 missing
```

Result: exit 0 for both.

## Scope

The commit adds the two grammar paths and their tests, this evidence file and
the regenerated `docs/evidence/INDEX.md`. Row grammar, the verdict, claim
signals, `--pr`/`--check` exits and every existing fixture are unchanged.
