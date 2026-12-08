"""Self-tests for tools/progress.py. Run with python3 tools/progress.test.py."""

import datetime as dt
import importlib.util
import os
import tempfile
import unittest
from pathlib import Path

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


DETAIL_SAMPLE = SAMPLE.replace(
    "[progress.milestones]",
    '[progress.detail]\nN0 = "boot · device and queues"\nN3 = "53 PSOs · 3 containers rebuilt · storage read"\n\n[progress.milestones]',
)


def sample():
    return _mod.parse_status(SAMPLE)


def detail_sample():
    return _mod.parse_status(DETAIL_SAMPLE)


class ParseTest(unittest.TestCase):
    def test_valid_block(self):
        progress = sample()
        self.assertEqual(progress["psos"], 53)
        self.assertEqual(progress["milestones"]["N3"], "partial")
        self.assertEqual(progress["detail"], {})

    def test_valid_detail_table(self):
        progress = detail_sample()
        self.assertEqual(progress["detail"]["N0"], "boot · device and queues")
        self.assertEqual(progress["detail"]["N3"], "53 PSOs · 3 containers rebuilt · storage read")

    def test_tests_sentinel_is_kept(self):
        self.assertEqual(sample()["tests"], "not measured")

    def test_tests_accepts_a_non_negative_integer(self):
        text = SAMPLE.replace('tests = "not measured"', "tests = 0")
        self.assertEqual(_mod.parse_status(text)["tests"], 0)

    def _assert_tests_rejected(self, value: str):
        text = SAMPLE.replace('tests = "not measured"', f"tests = {value}")
        with self.assertRaises(ValueError) as caught:
            _mod.parse_status(text)
        message = str(caught.exception)
        self.assertIn("tests", message)
        self.assertIn("non-negative integer", message)
        self.assertIn('"not measured"', message)

    def test_tests_rejects_an_unknown_string(self):
        self._assert_tests_rejected('"garbage"')

    def test_tests_rejects_a_numeric_string(self):
        self._assert_tests_rejected('"12"')

    def test_tests_rejects_a_negative_integer(self):
        self._assert_tests_rejected("-1")

    def test_tests_rejects_a_padded_sentinel(self):
        self._assert_tests_rejected('" not measured "')

    def test_unknown_detail_is_named(self):
        text = DETAIL_SAMPLE.replace("[progress.detail]", "[progress.detail]\nN7 = \"x\"", 1)
        with self.assertRaises(ValueError) as caught:
            _mod.parse_status(text)
        self.assertIn("N7", str(caught.exception))

    def test_overlong_detail_is_named(self):
        text = DETAIL_SAMPLE.replace(
            'N3 = "53 PSOs · 3 containers rebuilt · storage read"',
            'N3 = "' + ("x" * 65) + '"',
        )
        with self.assertRaises(ValueError) as caught:
            _mod.parse_status(text)
        self.assertIn("N3 detail exceeds 64", str(caught.exception))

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

    def test_details_render_under_the_matching_milestone(self):
        svg = _mod.render_svg(detail_sample(), TODAY)
        readme = _mod.render_readme(detail_sample(), TODAY)
        self.assertIn('class="detail">boot · device and queues</text>', svg)
        self.assertIn('class="detail">53 PSOs · 3 containers rebuilt · storage read</text>', svg)
        self.assertIn("N0: boot · device and queues; N3: 53 PSOs", readme)
        self.assertEqual(_mod.counts(detail_sample()), (1, 3, 3))

    def test_absent_details_are_byte_identical_to_the_old_contract(self):
        svg = _mod.render_svg(sample(), TODAY)
        readme = _mod.render_readme(sample(), TODAY)
        self.assertNotIn('class="detail"', svg)
        self.assertNotIn("Details:", readme)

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

    def test_svg_carries_its_own_opaque_light_card(self):
        svg = _mod.render_svg(sample(), TODAY)
        self.assertIn('rx="16"', svg)
        self.assertIn('fill="#ffffff"', svg)
        self.assertNotIn("@media", svg)

    def test_every_text_style_has_an_explicit_fill(self):
        svg = _mod.render_svg(detail_sample(), TODAY)
        for selector in (
            ".title", ".percent", ".big", ".muted-text",
            ".label", ".state", ".detail", ".stats",
        ):
            line = next((line for line in svg.splitlines() if selector + " {" in line), None)
            self.assertIsNotNone(line, selector)
            self.assertIn("fill:", line, selector)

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


class EncodingTest(unittest.TestCase):
    def test_panel_uses_real_separators_not_their_mojibake(self):
        readme = _mod.render_readme(detail_sample(), TODAY)
        self.assertIn("\u2014", readme)
        self.assertIn("\u00b7", readme)
        for broken in ("\ufffd", "\u00e2\u20ac", "\u00c2\u00b7"):
            self.assertNotIn(broken, readme)

    def test_generated_files_are_utf8_with_lf(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / "nested" / "panel.md"
            _mod.write_text(path, _mod.render_readme(detail_sample(), TODAY))
            raw = path.read_bytes()
        self.assertIn("\u2014".encode("utf-8"), raw)
        self.assertIn("\u00b7".encode("utf-8"), raw)
        self.assertNotIn(b"\r\n", raw)
        self.assertNotIn("\ufffd".encode("utf-8"), raw)


if __name__ == "__main__":
    unittest.main()
