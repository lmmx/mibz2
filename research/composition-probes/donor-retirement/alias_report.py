"""Audit every paired cut census and evaluate the frozen 20% storage screen."""

import csv
from pathlib import Path

GATES = (1, 8, 16, 2**32 - 1)


def rows(stem):
    """Load committed data without rounding."""
    with Path(__file__).with_name(stem + ".tsv").open() as stream:
        return [{k: int(v) for k, v in r.items()} for r in csv.DictReader(stream, delimiter="\t")]


def report():
    """Cross-check independent direct peaks and simultaneous lower bounds."""
    floors, aliases = rows("floor"), rows("aliases")
    assert [a["block"] for a in floors] == list(range(431))
    assert sum(a["n"] for a in floors) == 209706557
    assert len(aliases) == len(floors) * len(GATES)
    control = max(a["direct"] for a in floors)
    for g in GATES:
        selected = [a for a in aliases if a["gate"] == g]
        for a, b in zip(selected, floors, strict=True):
            assert all(a[k] == b[k] for k in ("block", "n", "direct"))
            assert b["fresh"] <= b["floor"] <= b["direct"]
            assert b["lineages"] <= b["points"] <= b["n"]
            assert b["fresh"] <= a["payload"] <= a["joint4"] <= a["joint"]
            assert b["floor"] <= a["joint"] <= a["payload"] + 8 * a["records"]
            assert a["records"] <= a["fragments"]
            if g == 1:
                assert a["joint"] == a["direct"] == a["payload"]
                assert a["fragments"] == a["divergent"] == 0
        print("gate", g, "divergences", sum(a["divergent"] for a in selected))
        for k in ("payload", "joint", "joint4"):
            peak = max(selected, key=lambda x: x[k])
            print(k, peak[k], "block", peak["block"], "within 80%", peak[k] * 5 <= control * 4)
    for k in ("direct", "fresh", "floor", "lineages", "points"):
        peak = max(floors, key=lambda x: x[k])
        print(k, peak[k], "block", peak["block"])
    print("descriptor family ruled out", 5 * max(a["floor"] for a in floors) > 4 * control)


if __name__ == "__main__":
    report()
