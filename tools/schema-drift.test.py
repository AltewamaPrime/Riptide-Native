#!/usr/bin/env python3
"""Fail when the Python tool constant tables drift from the Rust sources.

The Python tables stay the input under test: this file imports
tools/measurement-log.py and tools/memory-report.py instead of carrying a
third copy of the values. The Rust side is parsed from the source at run time.
"""

import ast
import importlib.util
from pathlib import Path
import re
import sys


ROOT = Path(__file__).resolve().parents[1]
MEASUREMENT_LOG = ROOT / "tools/measurement-log.py"
MEMORY_REPORT = ROOT / "tools/memory-report.py"
PRESENT_STATS = ROOT / "crates/riptide-render/src/present_stats.rs"
BUDGET = ROOT / "crates/riptide-mem/src/budget.rs"
ADDRESS = ROOT / "crates/riptide-mem/src/address.rs"

U64_MAX = (1 << 64) - 1
_TOOLS = {}
_RUST_U64_CONST = re.compile(r"\bpub const\s+([A-Z][A-Z0-9_]*)\s*:\s*u64\s*=\s*([^;]+);")


class DriftError(Exception):
    """A source could not be read or parsed for a constant group."""


class Check:
    __slots__ = ("label", "python_value", "rust_value", "python_ref", "rust_ref")

    def __init__(self, label, python_value, rust_value, python_ref, rust_ref):
        self.label = label
        self.python_value = python_value
        self.rust_value = rust_value
        self.python_ref = python_ref
        self.rust_ref = rust_ref


def _display(path):
    try:
        return path.relative_to(ROOT).as_posix()
    except ValueError:
        return str(path)


def _read(path):
    try:
        return path.read_text(encoding="utf-8")
    except OSError as exc:
        raise DriftError(f"cannot read {_display(path)}: {exc}") from exc


def _strip_comments(text):
    """Blank Rust comments while keeping every offset and line break intact."""
    chars = list(text)
    index = 0
    length = len(text)
    while index < length:
        if text.startswith("//", index):
            end = text.find("\n", index)
            if end < 0:
                end = length
            for offset in range(index, end):
                chars[offset] = " "
            index = end
        elif text.startswith("/*", index):
            end = text.find("*/", index + 2)
            end = length if end < 0 else end + 2
            for offset in range(index, end):
                if text[offset] != "\n":
                    chars[offset] = " "
            index = end
        elif text[index] == '"':
            index += 1
            while index < length:
                if text[index] == "\\":
                    index += 2
                elif text[index] == '"':
                    index += 1
                    break
                else:
                    index += 1
        elif text[index] == "'":
            end = text.find("'", index + 1)
            newline = text.find("\n", index + 1)
            if end >= 0 and (newline < 0 or end < newline):
                index = end + 1
            else:
                index += 1
        else:
            index += 1
    return "".join(chars)


def _read_rust(path):
    return _strip_comments(_read(path))


def _line_of(text, offset):
    return text.count("\n", 0, offset) + 1


def _constant_ref(path, name):
    source = _read(path)
    try:
        tree = ast.parse(source)
    except SyntaxError as exc:
        raise DriftError(f"{_display(path)}: cannot parse Python source: {exc}") from exc
    for node in tree.body:
        if isinstance(node, ast.Assign):
            targets = node.targets
        elif isinstance(node, ast.AnnAssign):
            targets = [node.target]
        else:
            continue
        if any(isinstance(target, ast.Name) and target.id == name for target in targets):
            return f"{_display(path)}:{node.lineno}"
    raise DriftError(f"{_display(path)}: cannot find {name}")


def _load_tool(path):
    if path in _TOOLS:
        return _TOOLS[path]
    name = "schema_drift_" + re.sub(r"\W", "_", path.stem)
    spec = importlib.util.spec_from_file_location(name, path)
    if spec is None or spec.loader is None:
        raise DriftError(f"cannot load {_display(path)}")
    module = importlib.util.module_from_spec(spec)
    sys.modules[name] = module
    try:
        spec.loader.exec_module(module)
    except Exception as exc:
        raise DriftError(f"cannot load {_display(path)}: {exc}") from exc
    _TOOLS[path] = module
    return module


def _tool_constant(tool, name, path):
    try:
        return getattr(tool, name)
    except AttributeError as exc:
        raise DriftError(f"{_display(path)}: missing {name}") from exc


def _eval_rust_int(expression, constants):
    """Evaluate the integer subset used by the Rust const tables."""
    text = expression.strip()
    text = re.sub(r"\bu64::MAX\b", str(U64_MAX), text)
    text = re.sub(r"\s+as\s+u64\b", "", text)
    text = re.sub(
        r"\b(0x[0-9A-Fa-f_]+|[0-9][0-9_]*)_?(?:u64|usize)\b",
        lambda match: match.group(1),
        text,
    )
    text = re.sub(
        r"\b(0x[0-9A-Fa-f_]+|[0-9][0-9_]*)\b",
        lambda match: match.group(1).replace("_", ""),
        text,
    )
    try:
        tree = ast.parse(text, mode="eval")
    except SyntaxError as exc:
        raise DriftError(f"cannot parse Rust integer expression {expression.strip()!r}") from exc

    operators = {
        ast.Add: lambda a, b: a + b,
        ast.Sub: lambda a, b: a - b,
        ast.Mult: lambda a, b: a * b,
        ast.Div: lambda a, b: a // b,
        ast.FloorDiv: lambda a, b: a // b,
        ast.Mod: lambda a, b: a % b,
        ast.LShift: lambda a, b: a << b,
        ast.RShift: lambda a, b: a >> b,
        ast.BitOr: lambda a, b: a | b,
        ast.BitAnd: lambda a, b: a & b,
    }

    def evaluate(node):
        if isinstance(node, ast.Expression):
            return evaluate(node.body)
        if isinstance(node, ast.Constant) and type(node.value) is int:
            return node.value
        if isinstance(node, ast.Name):
            if node.id in constants:
                return constants[node.id]
            raise DriftError(f"unknown Rust constant {node.id!r}")
        if isinstance(node, ast.UnaryOp) and isinstance(node.op, (ast.UAdd, ast.USub)):
            value = evaluate(node.operand)
            return value if isinstance(node.op, ast.UAdd) else -value
        if isinstance(node, ast.BinOp) and type(node.op) in operators:
            try:
                return operators[type(node.op)](evaluate(node.left), evaluate(node.right))
            except (ZeroDivisionError, ValueError) as exc:
                raise DriftError(f"cannot evaluate Rust integer expression {expression.strip()!r}") from exc
        raise DriftError(f"unsupported Rust integer expression {expression.strip()!r}")

    return evaluate(tree)


def _array_values(source, name, path):
    match = re.search(
        rf"\bconst\s+{re.escape(name)}\s*:\s*\[\s*u64\s*;\s*(?P<len>[0-9]+)\s*\]"
        rf"\s*=\s*\[(?P<body>[^\]]*)\]\s*;",
        source,
    )
    if match is None:
        raise DriftError(f"cannot find const {name} in {_display(path)}")
    values = [
        _eval_rust_int(item, {})
        for item in match.group("body").split(",")
        if item.strip()
    ]
    declared = int(match.group("len"))
    if declared != len(values):
        raise DriftError(f"{name} declares {declared} values but lists {len(values)}")
    return values, _line_of(source, match.start())


class _RustConstants:
    """Resolve only the Rust constants a check actually asks for."""

    def __init__(self, definitions):
        self._definitions = definitions
        self._values = {}
        self._resolving = set()

    def __contains__(self, name):
        return name in self._definitions or name in self._values

    def __getitem__(self, name):
        return self.resolve(name)

    def resolve(self, name):
        if name in self._values:
            return self._values[name]
        definition = self._definitions.get(name)
        if definition is None:
            raise DriftError(f"cannot find Rust constant {name}")
        expression, path, _ = definition
        if name in self._resolving:
            raise DriftError(f"{_display(path)}: cycle through {name}")
        self._resolving.add(name)
        try:
            value = _eval_rust_int(expression, self)
        except DriftError as exc:
            raise DriftError(f"{_display(path)}: cannot evaluate {name}: {exc}") from exc
        finally:
            self._resolving.discard(name)
        self._values[name] = value
        return value

    def ref(self, name):
        definition = self._definitions.get(name)
        if definition is None:
            raise DriftError(f"cannot find Rust constant {name}")
        _, path, line = definition
        return f"{_display(path)}:{line}"


def _rust_u64_constants(*sources):
    definitions = {}
    for path, source in sources:
        for match in _RUST_U64_CONST.finditer(source):
            definitions[match.group(1)] = (
                match.group(2),
                path,
                _line_of(source, match.start()),
            )
    return _RustConstants(definitions)


def _function_body(source, name, path):
    signature = re.search(rf"\bpub const fn\s+{re.escape(name)}\s*\(\)\s*->\s*Self\s*", source)
    if signature is None:
        raise DriftError(f"cannot find {name} in {_display(path)}")
    start = source.find("{", signature.end())
    if start < 0:
        raise DriftError(f"cannot find the body of {name} in {_display(path)}")
    depth = 0
    for offset in range(start, len(source)):
        if source[offset] == "{":
            depth += 1
        elif source[offset] == "}":
            depth -= 1
            if depth == 0:
                return source[start + 1:offset], start + 1, signature.start()
    raise DriftError(f"unbalanced body for {name} in {_display(path)}")


def _budget_fields(source, name, constants, path):
    body, body_start, function_offset = _function_body(source, name, path)
    fields = {}
    offsets = {}
    for match in re.finditer(r"\b([a-z_][a-z0-9_]*)\s*:\s*([^,\n]+),", body):
        field = match.group(1)
        if field == "profile":
            continue
        fields[field] = _eval_rust_int(match.group(2), constants)
        offsets[field] = body_start + match.start(2)
    if not fields:
        raise DriftError(f"cannot find budget fields in {name}")
    return fields, offsets, function_offset


def _histogram_checks():
    tool = _load_tool(MEASUREMENT_LOG)
    source = _read_rust(PRESENT_STATS)
    rust_values, rust_line = _array_values(source, "HISTOGRAM_EDGES_NS", PRESENT_STATS)
    python_values = tuple(_tool_constant(tool, "HISTOGRAM_EDGES_NS", MEASUREMENT_LOG))
    python_ref = _constant_ref(MEASUREMENT_LOG, "HISTOGRAM_EDGES_NS")
    rust_ref = f"{_display(PRESENT_STATS)}:{rust_line}"
    checks = []
    if len(python_values) != len(rust_values):
        checks.append(Check("length", len(python_values), len(rust_values), python_ref, rust_ref))
    for index, (python_value, rust_value) in enumerate(zip(python_values, rust_values)):
        checks.append(Check(
            f"HISTOGRAM_EDGES_NS[{index}]",
            python_value,
            rust_value,
            python_ref,
            rust_ref,
        ))
    return checks


def _budget_checks():
    tool = _load_tool(MEMORY_REPORT)
    budget_source = _read_rust(BUDGET)
    address_source = _read_rust(ADDRESS)
    rust_constants = _rust_u64_constants(
        (ADDRESS, address_source),
        (BUDGET, budget_source),
    )
    resources = tuple(_tool_constant(tool, "RESOURCES", MEMORY_REPORT))
    profile_caps = _tool_constant(tool, "PROFILE_CAPS", MEMORY_REPORT)
    if not isinstance(profile_caps, dict):
        raise DriftError(f"{_display(MEMORY_REPORT)}: PROFILE_CAPS is not a dict")
    python_ref = _constant_ref(MEMORY_REPORT, "PROFILE_CAPS")
    resources_ref = _constant_ref(MEMORY_REPORT, "RESOURCES")
    checks = []
    for function, profile in (("default_profile", "Default"), ("low_memory", "LowMemory")):
        fields, field_offsets, function_offset = _budget_fields(
            budget_source,
            function,
            rust_constants,
            BUDGET,
        )
        rust_names = tuple(fields)
        function_ref = f"{_display(BUDGET)}:{_line_of(budget_source, function_offset)}"
        if resources != rust_names:
            checks.append(Check(
                f"{profile} resource order",
                resources,
                rust_names,
                resources_ref,
                function_ref,
            ))
        caps = profile_caps.get(profile)
        if caps is None:
            checks.append(Check(f"{profile} caps", "missing", "present", python_ref, function_ref))
            continue
        caps = tuple(caps)
        if len(caps) != len(rust_names):
            checks.append(Check(
                f"{profile} resource count",
                len(caps),
                len(rust_names),
                python_ref,
                function_ref,
            ))
        for index, name in enumerate(resources):
            python_value = caps[index] if index < len(caps) else "missing"
            rust_ref = (
                f"{_display(BUDGET)}:{_line_of(budget_source, field_offsets[name])}"
                if name in field_offsets else function_ref
            )
            checks.append(Check(
                f"{profile}.{name}",
                python_value,
                fields.get(name, "missing"),
                python_ref,
                rust_ref,
            ))
    return checks


def _address_checks():
    tool = _load_tool(MEMORY_REPORT)
    source = _read_rust(ADDRESS)
    rust_constants = _rust_u64_constants((ADDRESS, source))
    python_ref = _constant_ref(MEMORY_REPORT, "DIRECTORY_ENTRIES")
    return [Check(
        "DIRECTORY_ENTRIES vs MAX_PAGE_INDEX",
        _tool_constant(tool, "DIRECTORY_ENTRIES", MEMORY_REPORT),
        rust_constants["MAX_PAGE_INDEX"],
        python_ref,
        rust_constants.ref("MAX_PAGE_INDEX"),
    )]


def _refs(checks):
    seen = []
    for check in checks:
        for ref in (check.python_ref, check.rust_ref):
            if ref not in seen:
                seen.append(ref)
    return seen


def main():
    groups = (
        ("present-stats histogram edges", _histogram_checks),
        ("memory budget caps", _budget_checks),
        ("memory address constants", _address_checks),
    )
    passed = 0
    failed = 0
    for name, build in groups:
        try:
            checks = build()
        except DriftError as exc:
            failed += 1
            print(f"FAIL {name}: {exc}")
            continue
        except Exception as exc:
            failed += 1
            print(f"FAIL {name}: unexpected {type(exc).__name__}: {exc}")
            continue
        mismatches = [
            check for check in checks
            if check.python_value != check.rust_value
        ]
        if not mismatches:
            passed += 1
            print(f"PASS {name}: {len(checks)} value(s) match ({', '.join(_refs(checks))})")
            continue
        failed += 1
        for check in mismatches:
            print(
                f"FAIL {name}: {check.label}: "
                f"{check.python_ref}={check.python_value} != "
                f"{check.rust_ref}={check.rust_value}"
            )
    print(f"schema-drift: {passed + failed} constant group(s): {passed} passed, {failed} failed")
    return 0 if failed == 0 else 1


if __name__ == "__main__":
    sys.exit(main())
