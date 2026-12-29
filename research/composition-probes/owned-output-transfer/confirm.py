"""Apply CONFIRM.md to the complete VM ledger without looking at thresholds by eye."""

import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

NAMES = "x4 d1200 alerts trail decoy mixed stair boundary".split()
ARMS = ["base", "ring", "coverage", "joint"]


def validate(rows):
    """Validate the full rotated schedule and return per-cell medians."""
    plan = [
        (name, i, arm)
        for name in NAMES
        for i in range(9)
        for arm in (ARMS[i % 4 :] + ARMS[: i % 4])
    ]
    cells = defaultdict(list)
    ids = {}
    if len(rows) != len(plan):
        raise ValueError("incomplete")
    for row, key in zip(rows, plan, strict=True):
        name, i, arm = key
        if (row["name"], row["round"], row["arm"]) != key or row["major"] or row["workers"] != 4:
            raise ValueError(key)
        if ids.setdefault(arm, row["binary"]) != row["binary"] or row["cap"] != row["len"]:
            raise ValueError("identity or length")
        cells[name, arm].append(
            dict(
                row,
                charged=row["tape"] + row["copies"] * 2 + row["extra1"] + row["extra2"],
                growth=row["prefix"] * 2 + row["eager"],
            )
        )
    if len(set(ids.values())) != len(ARMS):
        raise ValueError("aliased builds")
    return {
        k: {
            f: statistics.median(r[f] for r in cell)
            for f in (
                "initial",
                "epochs",
                "len",
                "faults",
                "peak",
                "ticks",
                "charged",
                "growth",
                "ns",
                "construct",
                "shrink",
                "free",
                "plan_ns",
            )
        }
        for k, cell in cells.items()
    }


def decide(m, arm):
    """Apply the frozen limits to one candidate."""
    stops = []
    flags = []
    for n in NAMES:
        b, c = m[n, "base"], m[n, arm]
        if c["len"] != b["len"]:
            raise ValueError(n)
        if c["peak"] > 1.05 * b["peak"]:
            stops.append(n + " peak")
        if n in ("x4", "d1200"):
            if c["faults"] > 1.05 * b["faults"]:
                stops.append(n + " faults")
            if c["ticks"] > 1.1 * b["ticks"]:
                flags.append(n + " CPU")
        if n == "x4" and arm in ("ring", "joint"):
            if c["charged"] > b["charged"] / 2 or c["faults"] >= b["faults"]:
                stops.append("transfer")
    if arm in ("coverage", "joint"):
        growth = [(m[n, "base"]["growth"], m[n, arm]["growth"]) for n in ("trail", "alerts")]
        if not any(b - c >= 2**20 and 2 * c <= b for b, c in growth) or any(
            c - b > 2**20 for b, c in growth
        ):
            stops.append("growth")
    return {"verdict": "STOP" if stops else "eligible for proposal", "stops": stops, "flags": flags}


if __name__ == "__main__":
    m = validate([json.loads(l) for l in Path(sys.argv[1]).read_text().splitlines()])
    for a in ARMS[1:]:
        print(a, decide(m, a))
    print("file arm", *next(iter(m.values())))
    for k, fields in m.items():
        print(*k, *fields.values())
