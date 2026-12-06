"""Self-tests for tools/anchor-check.py. Run with python tools/anchor-check.test.py."""

import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOL = Path(__file__).resolve().with_name("anchor-check.py")


class AnchorCheckTest(unittest.TestCase):
    def setUp(self):
        self._temporary = tempfile.TemporaryDirectory()
        self.workspace = Path(self._temporary.name)
        self.root = self.workspace / "repo"
        (self.root / "docs").mkdir(parents=True)

    def tearDown(self):
        self._temporary.cleanup()

    def write(self, relative, text):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding="utf-8")
        return path

    def write_bytes(self, relative, data):
        path = self.root / relative
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(data)
        return path

    def run_check(self, *arguments):
        return subprocess.run(
            [sys.executable, str(TOOL), "--root", str(self.root), *arguments],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )

    def check_doc(self, text):
        self.write("docs/check.md", text)
        return self.run_check("--path", "docs/check.md")

    def assert_problem(self, result, line, anchor):
        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            f"docs/check.md:{line} anchor=#{anchor} -> no heading",
            result.stderr,
        )

    def assert_summary(self, result, checked, files, problems, skipped, extra=""):
        self.assertIn(
            f"anchor-check: checked {checked} anchor link(s) in {files} file(s); "
            f"{problems} problem(s); skipped {skipped} out-of-scope link(s){extra}",
            result.stdout,
        )

    def test_a_good_anchor_passes(self):
        result = self.check_doc(
            "## Good Heading\n\nSee [text](#good-heading).\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)
        self.assertNotIn("anchor=#", result.stderr)

    def test_a_broken_anchor_is_named(self):
        result = self.check_doc(
            "## Good Heading\n\nSee [text](#missing-anchor).\n",
        )

        self.assert_problem(result, 3, "missing-anchor")
        self.assert_summary(result, 1, 1, 1, 0)

    def test_heading_punctuation_is_slugged(self):
        result = self.check_doc(
            "## Nonzero / plane_nonzero\n\nSee [field](#nonzero--plane_nonzero).\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)

    def test_an_emphasized_heading_anchor_passes(self):
        result = self.check_doc(
            "## _Foo_\n\nSee [text](#foo).\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)

    def test_an_emphasized_heading_does_not_keep_its_underscores(self):
        result = self.check_doc(
            "## _Foo_\n\nSee [text](#_foo_).\n",
        )

        self.assert_problem(result, 3, "_foo_")
        self.assert_summary(result, 1, 1, 1, 0)

    def test_a_strong_emphasized_heading_anchor_passes(self):
        result = self.check_doc(
            "## __Foo Bar__\n\nSee [text](#foo-bar).\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)

    def test_underscores_in_a_heading_code_span_are_literal(self):
        result = self.check_doc(
            "## `__init__` method\n\n"
            "[good](#__init__-method) [bad](#init-method)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 anchor=#init-method -> no heading",
            result.stderr,
        )
        self.assertNotIn("anchor=#__init__-method", result.stderr)
        self.assert_summary(result, 2, 1, 1, 0)

    def test_an_escaped_underscore_heading_is_literal(self):
        result = self.check_doc(
            "## \\_Foo\\_\n\n[good](#_foo_) [bad](#foo)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 anchor=#foo -> no heading",
            result.stderr,
        )
        self.assertNotIn("anchor=#_foo_", result.stderr)
        self.assert_summary(result, 2, 1, 1, 0)

    def test_a_setext_heading_anchor_passes(self):
        result = self.check_doc(
            "Setext Heading\n==============\n\nSee [text](#setext-heading).\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)

    def test_duplicate_headings_get_numbered_suffixes(self):
        result = self.check_doc(
            "## Repeat\n\n## Repeat\n\n## Repeat\n\n"
            "[first](#repeat) [second](#repeat-1) [third](#repeat-2)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 3, 1, 0, 0)

    def test_a_valid_cross_file_anchor_passes(self):
        self.write("docs/other.md", "## Target Heading\n")
        result = self.check_doc(
            "## Local\n\n[other](other.md#target-heading)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)
        self.assertNotIn(" -> ", result.stderr)

    def test_a_broken_cross_file_anchor_is_named(self):
        self.write("docs/other.md", "## Target Heading\n")
        result = self.check_doc(
            "## Local\n\n[other](other.md#missing-heading)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 -> docs/other.md#missing-heading -> no heading",
            result.stderr,
        )
        self.assert_summary(result, 1, 1, 1, 0)

    def test_a_missing_cross_file_target_is_named(self):
        result = self.check_doc(
            "## Local\n\n[other](missing.md#target-heading)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 -> docs/missing.md#target-heading -> no such file",
            result.stderr,
        )
        self.assert_summary(result, 1, 1, 1, 0)

    def test_a_parenthesized_cross_file_anchor_passes(self):
        self.write("docs/other_(v2).md", "## Target Heading\n")
        result = self.check_doc(
            "## Local\n\n[other](other_(v2).md#target-heading)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)
        self.assertNotIn(" -> ", result.stderr)

    def test_a_broken_parenthesized_cross_file_anchor_is_named(self):
        self.write("docs/other_(v2).md", "## Target Heading\n")
        result = self.check_doc(
            "## Local\n\n[other](other_(v2).md#missing-heading)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 -> docs/other_(v2).md#missing-heading -> no heading",
            result.stderr,
        )
        self.assert_summary(result, 1, 1, 1, 0)

    def test_a_missing_parenthesized_cross_file_target_is_named(self):
        result = self.check_doc(
            "## Local\n\n[other](other_(v2).md#target-heading)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 -> docs/other_(v2).md#target-heading -> no such file",
            result.stderr,
        )
        self.assert_summary(result, 1, 1, 1, 0)

    def test_an_escaped_parenthesis_destination_is_checked(self):
        self.write("docs/foo(v2).md", "## Target Heading\n")
        result = self.check_doc(
            "## Local\n\n[other](foo\\(v2\\).md#target-heading)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)
        self.assertNotIn(" -> ", result.stderr)

    def test_a_nested_parenthesized_target_is_checked(self):
        result = self.check_doc(
            "## Local\n\n[other](other_(v2_(beta)).md#target-heading)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 -> docs/other_(v2_(beta)).md#target-heading "
            "-> no such file",
            result.stderr,
        )
        self.assert_summary(result, 1, 1, 1, 0)

    def test_an_angle_destination_anchor_still_passes(self):
        self.write("docs/other file.md", "## Target Heading\n")
        result = self.check_doc(
            "## Local\n\n[other](<other file.md#target-heading>)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)
        self.assertNotIn(" -> ", result.stderr)

    def test_a_link_title_does_not_hide_the_anchor(self):
        self.write("docs/other.md", "## Target Heading\n")
        result = self.check_doc(
            '## Local\n\n[other](other.md#target-heading "Target section")\n',
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)
        self.assertNotIn(" -> ", result.stderr)

    def test_single_quoted_and_parenthesized_titles_still_work(self):
        self.write("docs/other.md", "## Target Heading\n")
        result = self.check_doc(
            "## Local\n\n"
            "[one](other.md#target-heading 'one') "
            "[two](other.md#target-heading (two))\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 2, 1, 0, 0)
        self.assertNotIn(" -> ", result.stderr)

    def test_images_and_escaped_links_are_skipped(self):
        result = self.check_doc(
            "## Local\n\n"
            "[ok](#local) ![alt](image_(v2).png#missing) "
            "\\[bad](missing_(v2).md#missing)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)

    def test_a_valid_repo_relative_anchor_outside_docs_passes(self):
        self.write("CONTRIBUTING.md", "# Contributing\n\n## Build\n")
        result = self.check_doc(
            "## Local\n\n[build](../CONTRIBUTING.md#build)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)
        self.assertNotIn(" -> ", result.stderr)

    def test_a_broken_repo_relative_anchor_is_named(self):
        self.write("CONTRIBUTING.md", "# Contributing\n\n## Build\n")
        result = self.check_doc(
            "## Local\n\n[build](../CONTRIBUTING.md#missing-heading)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 -> CONTRIBUTING.md#missing-heading -> no heading",
            result.stderr,
        )
        self.assert_summary(result, 1, 1, 1, 0)

    def test_a_missing_repo_relative_target_is_named(self):
        result = self.check_doc(
            "## Local\n\n[status](../STATUS.md#in-progress)\n",
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 -> STATUS.md#in-progress -> no such file",
            result.stderr,
        )
        self.assert_summary(result, 1, 1, 1, 0)

    def test_an_out_of_repo_cross_file_anchor_is_skipped(self):
        outside = self.workspace / "outside.md"
        outside.write_text("## Outside Heading\n", encoding="utf-8")
        result = self.check_doc(
            "## Local\n\n[outside](../../outside.md#outside-heading)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 0, 1, 0, 1)
        self.assertNotIn(" -> ", result.stderr)

    def test_a_non_markdown_cross_file_anchor_is_skipped(self):
        self.write("docs/image.png", "not a heading\n")
        result = self.check_doc(
            "## Local\n\n[image](image.png#target-heading)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 0, 1, 0, 1)
        self.assertNotIn(" -> ", result.stderr)

    def test_an_absolute_site_link_fragment_is_skipped(self):
        result = self.check_doc(
            "[site](/docs/other.md#missing-heading)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 0, 1, 0, 1)
        self.assertNotIn(" -> ", result.stderr)

    def test_an_external_url_fragment_is_skipped(self):
        result = self.check_doc(
            "[site](https://example.com/page#fragment)\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 0, 1, 0, 1)
        self.assertNotIn("anchor=#", result.stderr)

    def test_a_fence_like_info_line_does_not_close_the_fence(self):
        result = self.check_doc(
            "```\n[inside](#inside-fence)\n```text\n## Fake\n```\n\n[bad](#fake)\n",
        )

        self.assert_problem(result, 7, "fake")
        self.assert_summary(result, 1, 1, 1, 0)

    def test_a_utf8_bom_does_not_hide_the_first_heading(self):
        self.write_bytes(
            "docs/check.md",
            b"\xef\xbb\xbf# Title\n\n[top](#title)\n",
        )

        result = self.run_check("--path", "docs/check.md")

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)

    def test_a_heading_inside_a_fence_is_not_an_anchor(self):
        result = self.check_doc(
            "```\n## Fenced\n```\n\n[bad](#fenced)\n",
        )

        self.assert_problem(result, 5, "fenced")
        self.assert_summary(result, 1, 1, 1, 0)

    def test_a_link_inside_an_inline_code_span_is_ignored(self):
        result = self.check_doc(
            "## Local\n\n`[bad](#missing-heading)`\n",
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 0, 1, 0, 0)

    def test_a_cross_file_problem_can_be_allowlisted(self):
        self.write("docs/other.md", "## Target Heading\n")
        self.write("docs/check.md", "## Local\n\n[other](other.md#missing-heading)\n")
        self.write(
            "docs/anchor-allowlist.txt",
            "docs/check.md:3 -> docs/other.md#missing-heading\n",
        )

        result = self.run_check(
            "--path", "docs/check.md", "--allowlist", "docs/anchor-allowlist.txt"
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(
            result, 1, 1, 0, 0, "; allowlist 1 entries, 0 stale"
        )
        self.assertNotIn(" -> ", result.stderr)

    def test_a_repo_relative_problem_can_be_allowlisted(self):
        self.write("CONTRIBUTING.md", "# Contributing\n\n## Build\n")
        self.write(
            "docs/check.md",
            "## Local\n\n[build](../CONTRIBUTING.md#missing-heading)\n",
        )
        self.write(
            "docs/anchor-allowlist.txt",
            "docs/check.md:3 -> CONTRIBUTING.md#missing-heading\n",
        )

        result = self.run_check(
            "--path", "docs/check.md", "--allowlist", "docs/anchor-allowlist.txt"
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(
            result, 1, 1, 0, 0, "; allowlist 1 entries, 0 stale"
        )
        self.assertNotIn(" -> ", result.stderr)

    def test_an_allowlisted_problem_passes(self):
        self.write("docs/check.md", "## Local\n\n[bad](#missing-heading)\n")
        self.write(
            "docs/anchor-allowlist.txt",
            "docs/check.md:3 anchor=#missing-heading\n",
        )

        result = self.run_check(
            "--path", "docs/check.md", "--allowlist", "docs/anchor-allowlist.txt"
        )

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(
            result, 1, 1, 0, 0, "; allowlist 1 entries, 0 stale"
        )
        self.assertNotIn("anchor=#", result.stderr)

    def test_a_stale_allowlist_entry_fails(self):
        self.write("docs/check.md", "## Local\n\n[good](#local)\n")
        self.write(
            "docs/anchor-allowlist.txt",
            "docs/check.md:3 anchor=#missing-heading\n",
        )

        result = self.run_check(
            "--path", "docs/check.md", "--allowlist", "docs/anchor-allowlist.txt"
        )

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md:3 anchor=#missing-heading: "
            "ANCHOR_CHECK_STALE_ALLOWLIST: no such problem",
            result.stderr,
        )
        self.assert_summary(
            result, 1, 1, 0, 0, "; allowlist 1 entries, 1 stale"
        )

    def test_report_lists_counts_and_exits_zero(self):
        self.write("docs/check.md", "## Local\n\n[bad](#missing-heading)\n")

        result = self.run_check("--path", "docs/check.md", "--report")

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assertIn(
            "docs/check.md: 1 anchor link(s), 1 problem(s), 0 skipped",
            result.stdout,
        )
        self.assert_summary(result, 1, 1, 1, 0)
        self.assertIn(
            "docs/check.md:3 anchor=#missing-heading -> no heading",
            result.stderr,
        )

    def test_a_clean_tree_exits_zero_with_a_count(self):
        self.write("docs/nested/clean.md", "## Good\n\n[ok](#good)\n")

        result = self.run_check()

        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        self.assert_summary(result, 1, 1, 0, 0)

    def test_default_targets_scan_docs_recursively(self):
        self.write("docs/one.md", "## One\n\n[bad](#one-missing)\n")
        self.write("docs/nested/two.md", "## Two\n\n[bad](#two-missing)\n")

        result = self.run_check()

        self.assertEqual(result.returncode, 1, result.stdout + result.stderr)
        self.assertIn("docs/one.md:3 anchor=#one-missing -> no heading", result.stderr)
        self.assertIn(
            "docs/nested/two.md:3 anchor=#two-missing -> no heading",
            result.stderr,
        )
        self.assert_summary(result, 2, 2, 2, 0)

    def test_a_path_outside_the_root_is_an_input_error(self):
        with tempfile.TemporaryDirectory() as other:
            outside = Path(other) / "outside.md"
            outside.write_text("## Outside\n", encoding="utf-8")
            result = self.run_check("--path", str(outside))

        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn(
            f"ANCHOR_CHECK_INPUT: no such Markdown file: {outside}",
            result.stderr,
        )

    def test_a_missing_allowlist_is_an_input_error(self):
        self.write("docs/check.md", "## Local\n\n[good](#local)\n")

        result = self.run_check(
            "--path", "docs/check.md", "--allowlist", "docs/missing.txt"
        )

        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn("ANCHOR_CHECK_ALLOWLIST:", result.stderr)

    def test_a_malformed_allowlist_entry_is_an_input_error(self):
        self.write("docs/check.md", "## Local\n\n[good](#local)\n")
        self.write("docs/anchor-allowlist.txt", "not a problem row\n")

        result = self.run_check(
            "--path", "docs/check.md", "--allowlist", "docs/anchor-allowlist.txt"
        )

        self.assertEqual(result.returncode, 2, result.stdout + result.stderr)
        self.assertIn(
            "ANCHOR_CHECK_ALLOWLIST: docs/anchor-allowlist.txt:1: "
            "malformed entry: not a problem row",
            result.stderr,
        )


if __name__ == "__main__":
    unittest.main()
