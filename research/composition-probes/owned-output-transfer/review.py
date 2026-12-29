"""Independently reconstruct production diffs without importing the overlay generator."""

import hashlib
import json
import subprocess as sp
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PIN = "cb1d3f1beb1ce35c269798c526f4488a40e6f488"
C = "src/placed/contiguous.rs"
B = "src/placed/contiguous/budget.rs"
ALLOWED = {"ring": C, "coverage": B}


def check(ok, msg):
    """Fail even when assertions are disabled."""
    if not ok:
        raise ValueError(msg)


def tree(path):
    """Return the complete relative path to digest map of decoder sources."""
    return {
        p.relative_to(path).as_posix(): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in (path / "src").rglob("*")
        if p.is_file()
    }


def review(root):
    """Validate exact edits including every unchanged decoder file."""
    with tempfile.TemporaryDirectory() as td:
        src = Path(td)
        data = sp.check_output(["git", "archive", PIN, "src"], cwd=ROOT)
        sp.run(["tar", "x", "-C", td], input=data, check=True)
        base = tree(src)
        check(
            sp.check_output(["git", "rev-parse", PIN + ":src"], cwd=ROOT, text=True).strip()
            == "d5dde8bbe19f628e9aa7d9756bcc86975d3fe31b",
            "pin",
        )
        bridge = (root / "base/src/lib.rs").read_bytes()
        original = (src / "src/lib.rs").read_bytes()
        check(bridge.startswith(original) and b"unsafe" not in bridge[len(original) :], "bridge")
        for arm in ("base", "ring", "coverage", "ring+coverage"):
            sp.run(["tar", "x", "-C", td], input=data, check=True)
            expected = set()
            for part in arm.split("+"):
                if part == "base":
                    continue
                patch = HERE / "patches" / (part + ".patch")
                added = [l for l in patch.read_text().splitlines() if l.startswith("+")]
                check(
                    not any("unsafe" in l or "extern " in l or "from_raw" in l for l in added),
                    "new unsafe",
                )
                sp.run(["git", "apply", "--no-index", patch], cwd=src, check=True)
                expected.add(ALLOWED[part])
            actual = tree(src)
            check(
                set(actual) == set(base) and {p for p in base if actual[p] != base[p]} == expected,
                "scope",
            )
            actual["src/lib.rs"] = hashlib.sha256(bridge).hexdigest()
            check(actual == tree(root / arm), "staged mismatch")
            print(arm, "matches git apply", sorted(expected))


def ledger(path):
    """Recompute controlling byte and fault comparisons without the VM scorer."""
    from statistics import median

    rows = [json.loads(l) for l in path.read_text().splitlines()]
    for name in ("x4", "d1200", "trail", "alerts"):
        for arm in ("base", "ring", "coverage", "joint"):
            cell = [r for r in rows if (r["name"], r["arm"]) == (name, arm)]
            check(sorted(r["round"] for r in cell) == list(range(9)), "missing pair")
            check(all(r["major"] == 0 and r["len"] == r["cap"] for r in cell), "page or output")
            if arm in ("ring", "joint"):
                check(
                    all(
                        r["extra1"] % 416 == 0
                        and r["extra2"] % 192 == 0
                        and r["copies"] <= r["extra2"]
                        for r in cell
                    ),
                    "structural charges",
                )
            else:
                check(all(r["extra1"] == r["extra2"] == r["copies"] == 0 for r in cell), "control")
            charge = median(r["extra1"] + r["extra2"] + r["tape"] + 2 * r["copies"] for r in cell)
            growth = median(r["eager"] + 2 * r["prefix"] for r in cell)
            print(
                name,
                arm,
                "handoff",
                charge,
                "growth",
                growth,
                "faults",
                median(r["faults"] for r in cell),
            )


if __name__ == "__main__":
    review(Path(sys.argv[1]))
    if len(sys.argv) > 2:
        ledger(Path(sys.argv[2]))
