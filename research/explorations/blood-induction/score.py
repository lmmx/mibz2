#!/usr/bin/env python3
"""The frozen ratios of PREDICTIONS.md from `time` TSVs, one per process: python3 score.py A.tsv B.tsv C.tsv"""
import collections, statistics, sys

PAIRS = [(1, "blood-v6-32", "rust-bm8"), (2, "blood-owned32", "blood-v6-32"), (2, "rust-owned32", "rust-v6"),
         (3, "blood-owned32", "rust-owned32"), (3, "blood-owned-sized", "rust-owned-sized"),
         (4, "blood-v6-32", "blood-v6-sized"), (5, "blood-v6-first", "blood-v6-32")]

def quartiles(xs):
    return statistics.quantiles(xs, n=4, method="inclusive")

def verdict(q):
    return "faster" if q[1] <= .98 and q[2] < 1 else "slower" if q[1] >= 1.02 and q[0] > 1 else "level"

runs = []
for path in sys.argv[1:]:
    total = collections.defaultdict(dict)
    for line in open(path).read().splitlines()[1:]:
        arm, r, con, eli = line.split("\t")
        total[arm][int(r)] = float(con) + float(eli)
    runs.append(total)
print("shipped arm's interquartile range over its median:",
      *(f"{(q[2] - q[0]) / q[1]:.3f}" for q in (quartiles(list(t["rust-bm8"].values())) for t in runs)))
for n, a, b in PAIRS:
    qs = [quartiles([t[a][r] / t[b][r] for r in t[a]]) for t in runs]
    vs = {verdict(q) for q in qs}
    print(f"{n}  {a} / {b}: " + "  ".join(f"{q[1]:.3f} [{q[0]:.3f}, {q[2]:.3f}]" for q in qs)
          + "  -> " + (vs.pop() if len(vs) == 1 else "not separated"))
print("\nevery arm against the shipped kernel (median of each process)")
for a in runs[0]:
    print(f"{a:18}", *(f"{statistics.median(t[a][r] / t['rust-bm8'][r] for r in t[a]):.3f}" for t in runs))
