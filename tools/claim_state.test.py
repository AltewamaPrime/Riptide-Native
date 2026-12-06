#!/usr/bin/env python3
"""Self-tests for tools/claim_state.py, the shared claim rule (#996).

The fixtures cover each claim signal on its own, the no-signal case and two
assignees. The cross-tool test runs tools/claims.ps1 against a fake gh and
checks that its rows match both claim_state.classify and
claim-conflicts.issue_claim for the same payloads. No test touches the network.
"""

from __future__ import annotations

import importlib.util
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import unittest

_TOOLS = os.path.dirname(os.path.abspath(__file__))
_REPO = os.path.dirname(_TOOLS)
_SPEC = importlib.util.spec_from_file_location(
    "claim_state", os.path.join(_TOOLS, "claim_state.py")
)
_MOD = importlib.util.module_from_spec(_SPEC)
sys.modules[_SPEC.name] = _MOD
_SPEC.loader.exec_module(_MOD)

_CONFLICT_SPEC = importlib.util.spec_from_file_location(
    "claim_conflicts", os.path.join(_TOOLS, "claim-conflicts.py")
)
_CONFLICTS = importlib.util.module_from_spec(_CONFLICT_SPEC)
sys.modules[_CONFLICT_SPEC.name] = _CONFLICTS
_CONFLICT_SPEC.loader.exec_module(_CONFLICTS)

LABEL_ONLY = {
    "number": 11,
    "title": "docs: label claim",
    "labels": [{"name": "claim"}],
    "assignees": [],
}
TITLE_ONLY = {
    "number": 12,
    "title": "[claim] docs: title claim",
    "labels": [],
    "assignees": [],
}
ASSIGNEE_ONLY = {
    "number": 13,
    "title": "docs: assignee claim",
    "labels": [{"name": "documentation"}],
    "assignees": [{"login": "holder"}],
}
NONE = {
    "number": 14,
    "title": "docs: ordinary issue",
    "labels": [{"name": "documentation"}],
    "assignees": [],
}
TWO_ASSIGNEES = {
    "number": 15,
    "title": "docs: shared claim",
    "labels": [],
    "assignees": [{"login": "first"}, {"login": "second"}],
}
FIXTURES = (LABEL_ONLY, TITLE_ONLY, ASSIGNEE_ONLY, NONE, TWO_ASSIGNEES)


def claimed_by_conflicts(payload):
    issue = _CONFLICTS.issue_from_payload(payload)
    return _CONFLICTS.issue_claim(issue)[0] == "claimed"


class RuleTests(unittest.TestCase):
    def test_label_only_is_claimed(self):
        self.assertTrue(_MOD.classify(LABEL_ONLY)["claimed"])

    def test_title_only_is_claimed(self):
        self.assertTrue(_MOD.classify(TITLE_ONLY)["claimed"])

    def test_assignee_only_is_claimed(self):
        self.assertTrue(_MOD.classify(ASSIGNEE_ONLY)["claimed"])

    def test_no_signal_is_unclaimed(self):
        self.assertFalse(_MOD.classify(NONE)["claimed"])

    def test_two_assignees_are_claimed(self):
        self.assertTrue(_MOD.classify(TWO_ASSIGNEES)["claimed"])

    def test_label_and_title_match_case_insensitively(self):
        payload = {
            "number": 16,
            "title": "  [CLAIM] docs: shout",
            "labels": [{"name": "Claim"}],
            "assignees": [],
        }
        self.assertTrue(_MOD.classify(payload)["claimed"])

    def test_a_title_only_claim_is_marked_for_label_repair(self):
        self.assertTrue(_MOD.classify(TITLE_ONLY)["title_claim"])
        self.assertFalse(_MOD.classify(ASSIGNEE_ONLY)["title_claim"])
        self.assertFalse(_MOD.classify(NONE)["title_claim"])


class CrossToolTests(unittest.TestCase):
    def test_both_tools_classify_the_same_fixtures_identically(self):
        if os.name == "nt":
            shell = shutil.which("powershell")
        else:
            shell = shutil.which("pwsh")
        if not shell:
            self.skipTest("PowerShell is not available")

        payloads = [
            dict(payload, body="Owner: @holder\nStatus: active\n")
            for payload in FIXTURES
        ]
        expected = {
            payload["number"]
            for payload in payloads
            if _MOD.classify(payload)["claimed"]
        }
        conflicts = {
            payload["number"] for payload in payloads if claimed_by_conflicts(payload)
        }

        with tempfile.TemporaryDirectory(prefix="claim-state-") as root:
            fixture = os.path.join(root, "issues.json")
            with open(fixture, "w", encoding="utf-8") as handle:
                json.dump(payloads, handle)
            shim_dir = os.path.join(root, "bin")
            os.makedirs(shim_dir)
            if os.name == "nt":
                shim = r'''
$all = @(Get-Content -LiteralPath $env:CLAIM_FIXTURE -Raw | ConvertFrom-Json)
if ($all.Count -eq 1 -and $all[0] -is [array]) { $all = @($all[0]) }
if ($args.Count -ge 2 -and $args[1] -eq 'edit') { exit 0 }
ConvertTo-Json -InputObject $all -Depth 5
exit 0
'''
                with open(
                    os.path.join(shim_dir, "gh.ps1"), "w", encoding="utf-8", newline="\n"
                ) as handle:
                    handle.write(shim)
            else:
                # A shebang makes the shim executable through PATH under pwsh.
                shim = (
                    "#!" + sys.executable + "\n"
                    + "import json, os, sys\n"
                    + "if len(sys.argv) >= 3 and sys.argv[2] == 'edit':\n"
                    + "    raise SystemExit(0)\n"
                    + "with open(os.environ['CLAIM_FIXTURE'], encoding='utf-8') as stream:\n"
                    + "    json.dump(json.load(stream), sys.stdout)\n"
                )
                shim_path = os.path.join(shim_dir, "gh")
                with open(shim_path, "w", encoding="utf-8", newline="\n") as handle:
                    handle.write(shim)
                os.chmod(shim_path, 0o755)

            env = os.environ.copy()
            env["CLAIM_FIXTURE"] = fixture
            env["CLAIM_STATE_PYTHON"] = sys.executable
            env["PATH"] = (
                shim_dir
                if os.name == "nt"
                else shim_dir + os.pathsep + env.get("PATH", "")
            )
            command = [shell, "-NoProfile"]
            if os.name == "nt":
                command += ["-ExecutionPolicy", "Bypass"]
            command += ["-File", os.path.join(_TOOLS, "claims.ps1")]
            completed = subprocess.run(
                command,
                cwd=_REPO,
                env=env,
                capture_output=True,
                text=True,
                encoding="utf-8",
                errors="replace",
                timeout=120,
                check=False,
            )
            output = (completed.stdout or "") + (completed.stderr or "")
            self.assertEqual(completed.returncode, 0, output)
            rows = {
                int(number)
                for number in re.findall(r"(?m)^#(\d+)\s", completed.stdout or "")
            }
            self.assertEqual(rows, expected, output)
            self.assertEqual(rows, conflicts, output)
            # Label repair stays title-only: the assignee claims keep no label.
            self.assertIn(f"added label 'claim' to #{TITLE_ONLY['number']}", output)
            self.assertNotIn(
                f"added label 'claim' to #{ASSIGNEE_ONLY['number']}", output
            )
            self.assertNotIn(
                f"added label 'claim' to #{TWO_ASSIGNEES['number']}", output
            )


if __name__ == "__main__":
    unittest.main()
