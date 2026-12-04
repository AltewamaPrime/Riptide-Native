command: python3 -m venv /tmp/rt-venv && /tmp/rt-venv/bin/pip install -r tools/requirements-ci.txt && for test in tools/*.test.py; do /tmp/rt-venv/bin/python "$test" || exit 1; done
date: 2026-12-04
host: WSL/Linux; Rust 1.98.1; Python 3.14.7 venv with pefile 2024.8.26; no GPU; no title
result: 17 self-test files pass, status-check and wall-lookup exit 0, the strict-joins and diagnostics shader tests pass, and the frame-compare test fails under CI when the pinned interpreter cannot run.
title: Offline CI gates batch (#564, #565, #567, #568, #569, #574)

# Offline CI gates batch (#564, #565, #567, #568, #569, #574)

The Linux job now installs the Python test dependencies once and runs every
`tools/*.test.py` in one loop, then checks `docs/STATUS.md` against the newest wall
report and self-tests the wall-signature lookup. The shader job gains the opt-in
strict-joins test and the `diagnostics` feature test. Both jobs name the Python
interpreter, and the frame-compare test fails instead of skipping when the pin or CI
requires one.

## Python self-tests (#564, #565, #569)

```text
$ python3 -m venv /tmp/rt-venv
$ /tmp/rt-venv/bin/pip install -r tools/requirements-ci.txt
$ for test in tools/*.test.py; do /tmp/rt-venv/bin/python "$test" || exit 1; done
...
----------------------------------------------------------------------
Ran 46 tests in 0.005s

OK
...
loop_exit=0

$ python3 tools/status-check.py
status-check: counters agree with docs/evidence/2026-12-03/2026-12-03-native-wall-harness-removal-bracket.md
exit=0

$ python3 tools/wall-lookup.py --self-test
ok   run-214 removal: expected format-86-srv-detector, got ['format-86-srv-detector']
ok   run-1 import: expected d3d12-virtual-memory, got ['d3d12-virtual-memory']
ok   run-160 slot table: expected device-slot-57-graphics-pso, got ['device-slot-57-graphics-pso']
exit=0
```

17 files matched `tools/*.test.py`; every one exited 0. The loop excerpt keeps the
last summary block and the final count; the full run is the command above.

## Shader gates (#567, #574)

```text
$ VICTORY_STRICT_JOINS=1 cargo test --locked -p riptide-shader --lib a_missing_value_stays_missing_through_two_live_joins -- --ignored
running 1 test
test emit::lower::tests::a_missing_value_stays_missing_through_two_live_joins ... ok

test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 183 filtered out; finished in 0.00s

$ cargo test --locked -p riptide-shader --features diagnostics
test result: ok. 182 passed; 0 failed; 2 ignored; 0 measured; 0 filtered out; finished in 2.04s
```

## Frame-compare interpreter (#568)

```text
$ RIPTIDE_PYTHON=$(command -v python3) cargo test --locked -p riptide-render --test frame_compare_cli png_inputs_compare_rgba_pixels_and_reject_bad_files_with_names -- --nocapture
test png_inputs_compare_rgba_pixels_and_reject_bad_files_with_names ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.04s

$ CI=true RIPTIDE_PYTHON=/nonexistent/missing-interpreter cargo test --locked -p riptide-render --test frame_compare_cli png_inputs_compare_rgba_pixels_and_reject_bad_files_with_names
thread 'png_inputs_compare_rgba_pixels_and_reject_bad_files_with_names' panicked at crates/riptide-render/tests/frame_compare_cli.rs:352:13:
no Python interpreter found (tried RIPTIDE_PYTHON, python3, python, py -3), but a pinned RIPTIDE_PYTHON or CI requires one
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 2 filtered out; finished in 0.00s
negative_exit=101
```

The positive run prints no `skipping the capture-report check` line. An invalid pin no
longer falls through to another interpreter, so a broken pin is named, not hidden.
