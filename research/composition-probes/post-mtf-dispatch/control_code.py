"""Verify that disabling dispatch preserves the fixed clocks' compiled .text sections."""
import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import sys
import tempfile

sys.path.insert(0, str(Path(__file__).resolve().parent / "i9"))
import build  # noqa: E402

PARENT = build.screen.PIN
HEAD = "5013760c8fb5fc0fb286a0b7ed598c8e3904c1a4"
CONTROLS = [arm for arm in build.ARMS if not arm.endswith("_route")]


def section(path):
    header = subprocess.check_output(["readelf", "-W", "-S", path], text=True)
    fields = re.findall(r"\s\.text\s+PROGBITS\s+\w+\s+(\w+)\s+(\w+)\s", header)
    build.require(len(fields) == 1, "missing or ambiguous .text")
    offset, size = (int(x, 16) for x in fields[0])
    code = path.read_bytes()[offset:offset + size]
    build.require(size > 0 and len(code) == size, "empty or truncated .text")
    return code


def compile_fixed(path, pin):
    # Use the registered build function unmodified with just the two fixed
    # strategies. Both layouts use the same v5 clock. No arm gets timed.
    build.TARGET = path
    build.ARMS = CONTROLS
    return build.compile_clocks(pin)


def compare(parent, head, before, after):
    result = dict(parent=PARENT, candidate_head=HEAD, rustc=build.TOOLCHAIN, controls={})
    for name in CONTROLS:
        left, right = parent / name, head / name
        a, b = before[name], after[name]
        build.require(build.audit(name, left) == a, "changed parent " + name)
        build.require(build.audit(name, right) == b, "changed control " + name)
        for field in ("flags", "features", "rustflags", "layout", "details",
                      "function_disassembly_sha256_16"):
            build.require(a[field] == b[field], (name, field))
        code = section(left)
        build.require(code == section(right), "different .text " + name)
        result["controls"][name] = dict(flags=a["flags"], features=a["features"],
                                        rustflags=a["rustflags"], text_bytes=len(code),
                                        text_sha256=hashlib.sha256(code).hexdigest())
    return result


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--reuse", type=Path, nargs=2, metavar=("PARENT", "CURRENT"),
                    help="directories with the control builds and their original audit receipts")
    args = ap.parse_args()
    toolchain = subprocess.check_output(["rustc", "-V"], text=True).strip()
    build.require(toolchain == build.TOOLCHAIN, toolchain)
    build.validate_sources(json.loads(build.PLAN.read_text()))
    with tempfile.TemporaryDirectory() as work:
        if args.reuse:
            parent, head = args.reuse
            before = json.loads((parent / "parent.json").read_text())
            audit = json.loads((head / "audit.json").read_text())
            build.require(audit["pin"] == HEAD and audit["rustc"] == toolchain, "head")
            after = audit["arms"]
        else:
            parent, head = Path(work) / "baseline", Path(work) / "head"
            before = compile_fixed(parent, PARENT)
            after = compile_fixed(head, HEAD)
        print(json.dumps(compare(parent, head, before, after), indent=2))


if __name__ == "__main__":
    main()
