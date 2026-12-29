"""Fit per-block minimum times to groups, overflowing pairs and slow entries.

python3 fit.py CENSUS.tsv PERBLOCK_FIXED.tsv PERBLOCK_PRODUCTION.tsv
"""

import sys
from collections import defaultdict

import numpy as np

c = defaultdict(lambda: np.zeros(26))
for line in open(sys.argv[1]):
    f = line.split("\t")
    c[f[0], int(f[1])] += np.array([int(x) for x in f[3:]])


def times(path):
    return {(f[0], int(f[1])): float(f[5]) for f in (x.split("\t") for x in open(path)) if f[0] != "corpus"}


def fit(cols, t, names):
    x = np.column_stack([*cols, np.ones(len(t))])
    # weight by 1/t: relative errors
    w = 1 / t
    b, *_ = np.linalg.lstsq(x * w[:, None], t * w, rcond=None)
    err = np.median(np.abs(x @ b / t - 1))
    print("  " + ", ".join(f"{v:.1f} ns/{n}" for v, n in zip(b, [*names, "block"])) + f"; median error {err:.1%}")
    return b


tf, tp = times(sys.argv[2]), times(sys.argv[3])
keys = [k for k in tf if c[k][5] > 200]
q = np.array([c[k] for k in keys])
f, p = np.array([tf[k] for k in keys]), np.array([tp[k] for k in keys])
groups, over, slow, runs, looks = q[:, 5], q[:, 8 + 2 * 3 + 1], q[:, 4], q[:, 0], q[:, 2]
print(f"{len(keys)} blocks; sum of minima: fixed {f.sum() / 1e6:.2f} ms, production {p.sum() / 1e6:.2f} ms")
print("fixed:")
b = fit([groups, over], f, ["group", "overflow"])
print("production:")
fit([looks, runs], p, ["lookup", "run"])
ideal = f.sum() - b[1] * over.sum()
print(f"fixed with every overflow free: {ideal / p.sum():.3f} of production")
