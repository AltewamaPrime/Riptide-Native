"""Self-tests for tools/progress.py. Run with python3 tools/progress.test.py."""

import datetime as dt
import importlib.util
import os
import unittest

_TOOLS = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("progress", os.path.join(_TOOLS, "progress.py"))
_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mod)

TODAY = dt.date(2026, 12, 3)
SAMPLE = """before
<!-- progress:start -->
```toml
[progress]
psos = 53
draws = 0
presents = 0
tests = "not measured"

[progress.milestones]
N0 = "done"
N1 = "partial"
N2 = "partial"
N3 = "partial"
N4 = "not-started"
N5 = "not-started"
N6 = "not-started"
```
<!-- progress:end -->
after
"""


def sample():
    return _mod.parse_status(SAMPLE)


class ParseTest(unittest.TestCase):
    def test_valid_block(self):
        progress = sample()
        self.assertEqual(progress["psos"], 53)
        self.assertEqual(progress["milestones"]["N3"], "partial")

    def test_missing_counter_is_named(self):
        text = SAMPLE.replace("psos = 53\n", "")
        with self.assertRaises(ValueError) as caught:
            _mod.parse_status(text)
        self.assertIn("psos", str(caught.exception))

    def test_bad_state_is_named(self):
        text = SAMPLE.replace('N3 = "partial"', 'N3 = "active"')
        with self.assertRaises(ValueError) as caught:
            _mod.parse_status(text)
        self.assertIn("N3 state", str(caught.exception))

    def test_missing_milestone_is_named(self):
        text = SAMPLE.replace('N6 = "not-started"\n', "")
        with self.assertRaises(ValueError) as caught:
            _mod.parse_status(text)
        self.assertIn("N0-N6", str(caught.exception))

    def test_missing_block_is_named(self):
        with self.assertRaises(ValueError) as caught:
            _mod.parse_status("no markers")
        self.assertIn("no progress block", str(caught.exception))


class RenderTest(unittest.TestCase):
    def test_summary_and_caveat(self):
        progress = sample()
        self.assertEqual(_mod.counts(progress), (1, 3, 3))
        readme = _mod.render_readme(progress, TODAY)
        self.assertIn("1/7 milestones done", readme)
        self.assertIn("3 partial, 3 not started", readme)
        self.assertIn("Snapshot: 2026-12-03", readme)
        self.assertIn("PSOs: 53", readme)

    def test_svg_is_accessible_and_phone_sized(self):
        svg = _mod.render_svg(sample(), TODAY)
        self.assertIn('viewBox="0 0 640 480"', svg)
        self.assertIn('role="img"', svg)
        self.assertIn("<title", svg)
        self.assertIn("<desc", svg)
        self.assertIn("14%", svg)
        self.assertIn("1 done, 3 partial, 3 not started", svg)
        self.assertIn("font-size: 52px", svg)
        self.assertIn("Snapshot 2026-12-03", svg)
        self.assertIn('class="chip done"', svg)
        self.assertNotIn('width="430"', svg)

    def test_empty_state_renders_zero_without_hiding_caveat(self):
        text = SAMPLE
        for name in _mod.MILESTONES:
            text = text.replace(f'{name} = "done"', f'{name} = "not-started"')
            text = text.replace(f'{name} = "partial"', f'{name} = "not-started"')
        svg = _mod.render_svg(_mod.parse_status(text), TODAY)
        self.assertIn("0%", svg)
        self.assertIn("0 done, 0 partial, 7 not started", svg)

    def test_update_readme_replaces_only_the_block(self):
        block = _mod.render_readme(sample(), TODAY)
        updated = _mod.update_readme(SAMPLE, block)
        self.assertTrue(updated.startswith("before\n"))
        self.assertTrue(updated.endswith("after\n"))
        self.assertIn("1/7 milestones done", updated)
        self.assertEqual(updated.count(_mod.START), 1)

    def test_missing_readme_markers_are_named(self):
        with self.assertRaises(ValueError) as caught:
            _mod.update_readme("no markers", "x")
        self.assertIn("no progress block", str(caught.exception))

    def test_snapshot_date_override(self):
        self.assertEqual(_mod.parse_snapshot_date("2026-11-30"), dt.date(2026, 11, 30))
        with self.assertRaises(ValueError):
            _mod.parse_snapshot_date("not-a-date")


if __name__ == "__main__":
    unittest.main()
