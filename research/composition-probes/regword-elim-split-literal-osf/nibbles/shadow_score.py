"""Totals by arm and call, and per-metric comparisons with stock over all eight pairs."""
import csv
import sys

from score import compare

if __name__ == "__main__":
    obs = {}
    with open(sys.argv[1]) as table:
        rows = list(csv.DictReader(table, delimiter="\t"))
    assert len(rows) == 8 * 4 * 37
    assert len({(r["rep"], r["arm"], r["block"]) for r in rows}) == len(rows)
    for row in rows:
        arm = obs.setdefault(row["arm"], {})
        r = int(row["rep"])
        block = arm.setdefault(r, dict.fromkeys(("steps", "pages", "tape", "phase1", "phase2"), 0))
        for field in block:
            block[field] += int(row[field])
    print("arm\tmetric\tmedian\tstock_median\tratio\tlo\thi\twins")
    for arm, runs in sorted(obs.items()):
        assert sorted(runs) == list(range(1, 9))
        for r in runs.values():
            assert r["steps"] == 4318947
            r["combined"] = r["phase1"] + r["phase2"]
        for metric in ["tape", "phase1", "phase2", "combined"]:
            for control in obs["stock"].values():
                control["combined"] = control["phase1"] + control["phase2"]
            print(arm, metric, *compare(obs, 8, arm, "stock", metric), sep="\t")
