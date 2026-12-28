"""Audit the exact pair/stage set and independently fit the mean-block price."""
import csv
import json
from pathlib import Path
from statistics import mean, median
import sys

import numpy as np

root = Path(sys.argv[1])
sample = json.loads((Path(__file__).resolve().parents[1] / "join/sample.json").read_text())
prices = {}
for arm in "SGA":
    rows = {}
    with (root / "meter" / arm / "model.tsv").open() as src:
        for row in csv.DictReader(src, delimiter="\t"):
            stage = int(row["stage"])
            if stage >= 100:
                continue
            key = (row["set/pair"], stage)
            assert key not in rows
            rows[key] = int(row["cycles"])
    expected = {(f"{s}/{a}+{b}", i) for s, pairs in sample.items() for a, b in pairs for i in range(1, 9)}
    assert rows.keys() == expected, (arm, expected ^ rows.keys())
    prices[arm] = rows

for s, pairs in sample.items():
    blocks = np.loadtxt(root / f"{s}.blocks", dtype=int)
    assert np.array_equal(blocks[:, 0], np.arange(len(blocks)))
    names = [f"{s}/{a}+{b}" for a, b in pairs]
    def cost(arm):
        return np.array([[prices[arm][p, i] for i in range(1, 9)] for p in names]) / 2
    stock, guarded, apart = map(cost, "SGA")
    # Center predictors on the full-file means. The intercept is the target.
    full = blocks[blocks[:, 5] >= 65536]
    x = blocks[pairs].mean(axis=1)[:, [4, 3]] - full[:, [4, 3]].mean(axis=0)
    design = np.column_stack((np.ones(len(pairs)), x))
    print(s, len(pairs), "pairs,", len(full), "full blocks")
    for what, diff in [("total", stock - guarded), ("loop", apart - guarded)]:
        savings = diff.sum(axis=1)
        fit, _, rank, _ = np.linalg.lstsq(design, savings, rcond=None)
        assert rank == 3
        print(f"{what} sample {mean(savings):.1f} median {median(savings):.1f} "
              f"range {min(savings):.1f}..{max(savings):.1f} file fit {fit[0]:.1f}")
    print("guarded minus stock per stage", *(round(v, 1) for v in (guarded - stock).mean(axis=0)))
