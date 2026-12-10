"""Verify the profiling patches preserve every pre-existing scalar source line."""

import importlib.util
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
spec = importlib.util.spec_from_file_location("strict_build", HERE / "build.py")
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)
base = subprocess.check_output(
    ["git", "show", build.BASE + ":src/open/endpoint.rs"], cwd=ROOT
).decode()
for arm in ["minimal", "mirrored", "hoisted"]:
    with tempfile.TemporaryDirectory() as tmp:
        d = Path(tmp)
        (d / "src/open").mkdir(parents=True)
        f = d / "src/open/endpoint.rs"
        f.write_text(base)
        subprocess.run(
            ["patch", "--silent", "-p1", "-i", str(HERE / f"{arm}.patch")], cwd=d, check=True
        )
        candidate = f.read_text()
    start = candidate.index(
        "    /// Same ordinary birth" if arm == "hoisted" else "    /// A certified run"
    )
    end = candidate.index("    /// The elimination's steps", start)
    original = candidate[:start] + candidate[end:]
    gate = (HERE / "mirrored-gate.inc").read_text() if arm == "mirrored" else build.GATE
    assert original.count(gate) == 1
    assert original.replace(gate, "") == base, arm
    added = "\n".join(
        line[1:]
        for line in (HERE / f"{arm}.patch").read_text().splitlines()
        if line.startswith("+") and not line.startswith("+++")
    )
    assert "unsafe" not in added, arm
    print(arm + ": scalar source unchanged; zero unsafe additions")
