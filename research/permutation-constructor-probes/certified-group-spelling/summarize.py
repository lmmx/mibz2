"""Reconcile both passes with pinned scalar and Rust per-block totals."""
from collections import Counter, defaultdict
import csv
from pathlib import Path
import sys

here = Path(__file__).resolve().parent
base = here.parents[2] / "docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry"

def read(path):
    with Path(path).open() as src:
        return list(csv.DictReader(src))

def counts(path):
    out = defaultdict(Counter)
    for row in read(path):
        c = out[int(row["block"]), int(row["multi"])]
        assert row["metric"] not in c
        c[row["metric"]] = int(row["count"])
    return out

six, full = map(counts, sys.argv[1:])
six_ids = {int(r["block"]) for r in read(base / "input.csv")}
assert {n for n, _ in six} == six_ids == {0, 2, 85, 143, 207, 210}
assert six == {key: value for key, value in full.items() if key[0] in six_ids}
assert {n for n, _ in full} == set(range(233))
rust = read(base / "induction/absorb/blocks.csv")
groups = [r for r in read(base / "horizon/blocks.csv") if r["limit"] == "16"]
for i in range(233):
    s, m = full[i, 0], full[i, 1]
    c = s + m
    h, r = groups[i], rust[i]
    assert i == int(r["block"]) == int(h["block"])
    assert c["cuts"] == int(r["steps"]) == int(h["steps"])
    assert c["groups"] == int(h["snapshots"]) and s["groups"] == int(h["single"])
    assert c["entry_births"] == int(r["rules"]) == int(h["joins"])
    assert c["inline"] == int(r["short_rules"])
    assert c["entry_births"] == c["inline"] + c["long"]
    assert c["cuts"] == c["entry_births"] + sum(c[k] for k in ("empty_left", "empty_right", "both_empty"))
    assert c["uses_group_result"] == 0
fields = sorted(set.union(*(set(c) for c in full.values())) | {"uses_group_result"})
writer = csv.writer(sys.stdout, lineterminator="\n")
writer.writerow(["metric", "six_all", "six_multi", "all_233", "multi_233"])
for key in fields:
    writer.writerow([key, *(sum(c[key] for (_, m), c in data.items() if m or not multi_only)
                            for data in (six, full) for multi_only in (False, True))])
