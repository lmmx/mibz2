"""Resolve the cited declarations against the exact modules in the replay."""

import csv
from pathlib import Path
import re
import subprocess
import sys
from tempfile import TemporaryDirectory


def check(table, root, modules):
    """Check source line, declaration identity and approved proof dependencies."""
    with table.open() as f:
        entries = list(csv.DictReader(f, delimiter="\t"))
    names = [d["declaration"] for d in entries]
    for entry in entries:
        path, index = entry["source"].rsplit(":", 1)
        source = root / path if "/" in path else table.parent / path
        line = source.read_text().splitlines()[int(index) - 1]
        if entry["declaration"].split(".")[-1] not in line:
            raise SystemExit(f"Stale source location {entry}")
    with TemporaryDirectory() as tmp:
        probe = Path(tmp) / "Ledger.lean"
        probe.write_text(
            "".join(f"import {m}\n" for m in modules)
            + "".join(f"#print axioms {n}\n" for n in names)
        )
        result = subprocess.run(
            ["lean", "-DwarningAsError=true", str(probe)], stdout=subprocess.PIPE, text=True
        )
        print(result.stdout, end="")
        result.check_returncode()
    seen = []
    pattern = r"'([^']+)' (?:does not depend on any axioms|depends on axioms: \[([^\]]*)\])"
    for name, deps in re.findall(pattern, result.stdout):
        seen.append(name)
        extra = set(re.split(r",\s*", deps)) - {"", "propext", "Classical.choice", "Quot.sound"}
        if extra:
            raise SystemExit(f"{name}: unexpected proof dependencies {extra}")
    if not names or seen != names or len(set(names)) != len(names):
        raise SystemExit(f"Check ledger output and names: {set(names) ^ set(seen)}")
    print(f"Checked {len(names)} declarations and their axiom dependencies in {table.name}")


if __name__ == "__main__":
    check(Path(sys.argv[1]), Path(sys.argv[2]), sys.argv[3:])
