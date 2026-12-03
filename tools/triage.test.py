"""Self-tests for tools/triage.py. Run with python3 tools/triage.test.py."""

import importlib.util
import json
import os
import unittest

_TOOLS = os.path.dirname(os.path.abspath(__file__))
_spec = importlib.util.spec_from_file_location("triage", os.path.join(_TOOLS, "triage.py"))
_mod = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(_mod)

CLEAN = """\
D3D12-DEVICE mode=real feature=12_0
D3D12-QUEUE created kind=0 (DIRECT)
D3D12-PSO compute object=0x1 root=0x2 bytes=100
D3D12-STREAM after close: lists=581 calls=591 draws=0 dispatches=0 copies=0
"""

NOT_IMPLEMENTED = """\
D3D12-DEVICE mode=real feature=12_0
D3D12-PSO compute object=0x1 root=0x2 bytes=100
MISSING-D3D12 Device.Unknown from game.exe+0x123 -> E_NOTIMPL
"""

REMOVAL = """\
D3D12-DEVICE mode=real feature=12_0
BEHAVIOR call #1 Device.A hr=0x0
BEHAVIOR call #2 Device.B hr=0x0
BEHAVIOR call #3 Device.C hr=0x0
BEHAVIOR call #4 Device.D hr=0x0
BEHAVIOR call #5 Device.E hr=0x0
BEHAVIOR call #6 Device.F hr=0x0
DEVICE-REMOVED first=true label=Device.G reason=0x887a0001
BEHAVIOR call #7 Device.H hr=0x0
BREAKPOINT rip=0x7ffe00001234 game.exe+0x1234
"""

MINIMAL = "a line that is not a loader event\n"


class AnalysisTest(unittest.TestCase):
    def test_clean_run(self):
        report = _mod.analyse(CLEAN.splitlines())
        self.assertEqual(report["verdict"], "clean-stop")
        self.assertEqual(report["run"]["pso_objects"], 1)
        self.assertEqual(report["run"]["stream"]["lists"], 581)

    def test_not_implemented_wall(self):
        report = _mod.analyse(NOT_IMPLEMENTED.splitlines())
        self.assertEqual(report["verdict"], "E_NOTIMPL wall")
        text = _mod.render_text(report)
        self.assertIn("first removal: not present", text)
        self.assertIn("exception: not present", text)

    def test_removal_then_assert(self):
        report = _mod.analyse(REMOVAL.splitlines())
        self.assertEqual(report["verdict"], "assert-after-removal")
        self.assertEqual(report["first_removal"]["label"], "Device.G")
        self.assertEqual(len(report["first_removal"]["calls_before"]), 5)
        self.assertEqual(report["exception"]["module"], "game.exe")
        self.assertEqual(report["exception"]["offset"], "0x1234")
        self.assertEqual(report["last_calls"][-1]["call"], 7)

    def test_absent_sections_are_not_invented(self):
        report = _mod.analyse(MINIMAL.splitlines())
        self.assertEqual(report["verdict"], "unknown")
        text = _mod.render_text(report)
        self.assertIn("run: not present", text)
        self.assertIn("first removal: not present", text)
        self.assertIn("last calls: not present", text)
        self.assertIn("exception: not present", text)

    def test_nonzero_hresults_deduplicate(self):
        report = _mod.analyse(
            """\
BEHAVIOR call #1 Device.A hr=0x80004001
BEHAVIOR call #2 Device.A hr=0x80004001
BEHAVIOR call #3 Device.B hr=0x80070057
""".splitlines()
        )
        self.assertEqual(
            report["nonzero_hresults"],
            [
                {"method": "Device.A", "hr": "0x80004001", "count": 2},
                {"method": "Device.B", "hr": "0x80070057", "count": 1},
            ],
        )

    def test_missing_call_is_a_wall_and_names_the_symbol(self):
        report = _mod.analyse(
            """\
D3D12-DEVICE mode=real feature=12_0
D3D12-PSO compute object=0x1000 root=0x2000 bytes=38248
MISSING-CALL xg_xs.dll!XGSuggestSwizzleMode from game_scarlett_master.exe+0x4eccca7 -> 0x80004001
MISSING-CALL xg_xs.dll!XGCreateTextureComputer from game_scarlett_master.exe+0x16f7146 -> 0x80004001
EXCEPTION first code=0xc0000005 rip=0x7ff8cb2971fb game_scarlett_master.exe+0x16f71fb info0=0x0 info1=0x500000040
""".splitlines()
        )
        self.assertEqual(report["verdict"], "E_NOTIMPL wall")
        self.assertEqual(len(report["missing_calls"]), 2)
        text = _mod.render_text(report)
        self.assertIn("missing calls:", text)
        self.assertIn("xg_xs.dll!XGSuggestSwizzleMode", text)

    def test_non_notimpl_missing_call_is_still_a_wall(self):
        report = _mod.analyse(
            "MISSING-CALL d3d12.dll!Device.Foo from game.exe+0x10 -> 0x80070057\n".splitlines()
        )
        self.assertEqual(report["verdict"], "MISSING-CALL wall")
        self.assertIn("d3d12.dll!Device.Foo", _mod.render_text(report))

    def test_bare_hex_breakpoint_is_kept(self):
        report = _mod.analyse(
            """\
D3D12-DEVICE mode=real feature=12_0
DEVICE-REMOVED first=true label=Device.CreateConstantBufferView reason=0x887a0001 (DXGI_ERROR_INVALID_CALL)
BREAKPOINT rip=0x7ffe00001234 0x7ffe00001234
""".splitlines()
        )
        self.assertEqual(report["verdict"], "assert-after-removal")
        self.assertEqual(report["exception"]["module"], "0x7ffe00001234")
        self.assertEqual(report["exception"]["offset"], "")
        self.assertIn("exception: rip=0x7ffe00001234 0x7ffe00001234", _mod.render_text(report))

    def test_json_is_serialisable(self):
        report = _mod.analyse(REMOVAL.splitlines())
        encoded = json.loads(json.dumps(report))
        self.assertEqual(encoded["verdict"], "assert-after-removal")
        self.assertEqual(encoded["last_calls"][-1]["call"], 7)
        self.assertIn("nonzero_hresults", encoded)
        self.assertNotIn("ignored_hresults", encoded)


if __name__ == "__main__":
    unittest.main()
