#!/usr/bin/env python3
"""Per-arm predicted cycles a call (sum over reported loops of trips x cycles/iter, over calls),
ratio to arm A, and the ranking at the projectors' 8.5% resolution. Usage: rank.py TSV..."""
import collections
import sys

RES = 0.085


def rank(path):
    tot = collections.defaultdict(float)
    calls = {}
    for line in open(path):
        w = line.rstrip("\n").split("\t")
        arm = w[0]
        tot[arm] += float(w[-2])
        calls[arm] = float(w[-1]) or 1.0
    per = {a: tot[a] / calls[a] for a in tot}
    a = per["A"]
    rows = sorted(per.items(), key=lambda x: x[1])
    print(f"# {path}: predicted cycles a call in the reported loops; ratio to A; tie class at {RES:.1%}")
    cls, base = 0, None
    for k, v in rows:
        if base is None or v > base * (1 + RES):
            cls += 1
            base = v
        print(f"{k}\t{v:.0f}\t{v / a:.4f}\tclass {cls}")


for p in sys.argv[1:]:
    rank(p)
