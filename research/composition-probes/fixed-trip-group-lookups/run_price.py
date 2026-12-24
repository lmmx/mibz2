"""How stable is the per-run coefficient? python3 run_price.py CENSUS.tsv PERBLOCK_PRODUCTION.tsv"""

import sys
from collections import defaultdict

import numpy as np

c = defaultdict(lambda: np.zeros(26))
for line in open(sys.argv[1]):
    f = line.split("\t")
    c[int(f[1])] += np.array([int(x) for x in f[3:]])
t = {int(f[1]): float(f[5]) for f in (x.split("\t") for x in open(sys.argv[2])) if f[0] != "corpus"}
models = {"symbols, runs": [1, 0], "lookups, runs": [2, 0], "lookups, runs, slow entries": [2, 0, 4]}
for least in (0, 200):
    keys = [k for k in sorted(t) if c[k][5] > least]
    q, y = np.array([c[k] for k in keys]), np.array([t[k] for k in keys])
    print(f"## {len(keys)} blocks of more than {least} groups (ns each, then ns a block)")
    for name, cols in models.items():
        for weight, w in (("plain", np.ones(len(y))), ("relative", 1 / y)):
            x = np.column_stack([q[:, cols], np.ones(len(y))])
            b = np.linalg.lstsq(x * w[:, None], y * w, rcond=None)[0]
            r2 = 1 - ((y - x @ b) ** 2).sum() / ((y - y.mean()) ** 2).sum()
            print(f"{name}\t{weight}\t" + "\t".join(f"{v:.2f}" for v in b) + f"\tR2 {r2:.4f}")
