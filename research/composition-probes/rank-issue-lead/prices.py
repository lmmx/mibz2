"""Reprice the exact 431 responses and aggregate complete-copy VM pairs."""

import csv
import itertools
from pathlib import Path
from statistics import median
import sys


def read(path, names, floating=()):
    with Path(path).open() as f:
        rows = list(csv.DictReader(f, delimiter="\t"))
    count = len(rows)
    keyed = {
        tuple(int(r[n]) for n in names): {
            k: float(v) if k in floating else int(v) for k, v in r.items()
        }
        for r in rows
    }
    assert len(keyed) == count
    return keyed


arms = range(3)
powers = (1, 2, 4)
epochs = range(1, 7)
blocks = range(431)
baseline = read(sys.argv[1], ("block", "k"), ("orderbits",))
prices = read(sys.argv[2], ("block", "k", "mode"))
runs = read(sys.argv[3], ("block", "k", "mode", "round"))
assert len(baseline) == 1293 and len(prices) == 3879 and len(runs) == 27153
methods = ("exact", "overlap", "carry")
orders = [tuple(arms)] + list(itertools.permutations(arms))
large = [i for i in blocks if baseline[i, 1]["visits"] >= 100000]
assert len(large) == 233
for i, k in itertools.product(blocks, powers):
    base = baseline[i, k]
    for key in ("visits", "finish", "pending", "lead", "lazy", "eager"):
        assert base[key] == prices[i, k, 0][key], (i, k, key)
    for mode in arms:
        cost = prices[i, k, mode]
        assert cost["visits"] == base["visits"]
        assert prices[i, 1, mode]["stores"] == cost["stores"]
        for e in range(7):
            run = runs[i, k, mode, e]
            assert run["bytes"] == base["bytes"]
            assert run["position"] == orders[e].index(mode)
            assert run["cpu_ns"] > 0 and run["wall_ns"] > 0
assert sum(prices[i, 1, 0]["stores"] for i in blocks) * 4 == 560086168


def total(k, mode, e, name):
    return sum(runs[i, k, mode, e][name] for i in blocks)


def middle(k, mode, key):
    return median(prices[i, k, mode][key] for i in large)


def ratios(k, mode, name):
    return [total(k, mode, e, name) / total(k, 0, e, name) for e in epochs]


for k, mode in itertools.product(powers, arms):
    print("power", k, methods[mode])
    print("stores", sum(prices[i, k, mode]["stores"] for i in blocks),
          "peak", max(prices[i, k, mode]["pending"] for i in blocks),
          "sum finish", sum(prices[i, k, mode]["finish"] for i in blocks))
    print("large p50 lead lazy eager", *(middle(k, mode, j) for j in ("lead", "lazy", "eager")))
    for t in ("cpu_ns", "wall_ns"):
        print(t, "ms", *(round(total(k, mode, e, t) / 1e6, 3) for e in epochs))
        r = ratios(k, mode, t)
        print("ratio min median max", *(round(f(r), 6) for f in (min, median, max)))
    if k == 2 and mode:
        saved = 1 - (middle(k, mode, "lead") - 2) / (middle(k, 0, "lead") - 2)
        cpu = median(ratios(k, mode, "cpu_ns"))
        print("recovered", round(saved, 6), "within screen", saved >= 0.5 and cpu <= 1.05)
for k in (2, 4):
    for mode in arms:
        print(k, methods[mode], "vs k1 same writes", round(median(
            total(k, mode, e, "cpu_ns") / total(1, mode, e, "cpu_ns") for e in epochs), 6))
