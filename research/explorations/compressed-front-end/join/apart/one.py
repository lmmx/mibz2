#!/usr/bin/env python3
"""one.sh's prices beside the shipped tree's and the join's of ../results, thousands of model cycles a block. usage: one.py RESULTS"""
import pathlib
import sys
from collections import defaultdict

HERE = pathlib.Path(__file__).resolve().parent
NAMES = {1: "huffman", 2: "front", 3: "constructor", 4: "wiring", 5: "edit", 6: "walk", 9: "inverse", 7: "finish", 8: "pool"}
t = defaultdict(lambda: defaultdict(dict))
for arm, p in (("S", HERE.parent / "results/S"), ("J", HERE.parent / "results/J"), ("A", pathlib.Path(sys.argv[1]) / "A")):
    head, *rows = (p / "model.tsv").read_text().splitlines()
    c, l2 = head.split("\t").index("cycles"), head.split("\t").index("l2_misses")
    for r in rows:
        r = r.split("\t")
        if int(r[1]) in NAMES:
            t[r[0]][NAMES[int(r[1])]][arm] = (int(r[c]) / 2e3, int(r[l2]) / 2e3)
pairs = [p for p in t if any("A" in v for v in t[p].values())]
print(f"{'':24}{'shipped':>10}{'join':>10}{'apart':>10}{'apart-join':>12} | second-level misses, thousands: join, apart")
for name, ps in [(p, [p]) for p in pairs] + [("mean", pairs)] * (len(pairs) > 1):
    for stage in list(NAMES.values()) + ["all"]:
        pick = [stage] if stage != "all" else list(NAMES.values())
        v = {a: [sum(t[p][s].get(a, (0, 0))[k] for p in ps for s in pick) / len(ps) for k in (0, 1)] for a in "SJA"}
        if any(v[a][0] for a in v) and (stage == "all" or name == "mean"):
            print(f"{name:12}{stage:12}{v['S'][0]:10.1f}{v['J'][0]:10.1f}{v['A'][0]:10.1f}{v['A'][0] - v['J'][0]:+12.1f} | {v['J'][1]:8.2f}{v['A'][1]:8.2f}")
