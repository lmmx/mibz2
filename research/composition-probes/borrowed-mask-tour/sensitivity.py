"""Diagnostics only. Resample the paired orders together, never individual arms."""

import csv
import random
import statistics as stats

from interaction import fmt, ratios
from score import load, results


def rounds(label):
    table = load(label)
    order = {}
    with (results / (label + ".tsv")).open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            order.setdefault(int(row["round"]), []).append(row["arm"])
    n = len(order)
    assert n % 2 == 0 and len(next(iter(table.values()))) == n
    for i in range(0, n, 2):
        assert order[i] == order[i + 1][::-1]
        assert len(order[i]) == len(table)
    print(label, n // 2, "balanced pairs of rounds")
    return table


def report(what, v):
    rng = random.Random(3200)
    blocks = [v[i : i + 2] for i in range(0, len(v), 2)]
    boot = sorted(
        stats.median(x for b in rng.choices(blocks, k=len(blocks)) for x in b)
        for _ in range(10_000)
    )
    print(
        what,
        *fmt(
            [
                stats.median(v),
                boot[249],
                boot[9749],
                stats.median(v[::2]),
                stats.median(v[1::2]),
            ]
        ),
    )


def divide(x, y):
    assert len(x) == len(y)
    return [a / b for a, b in zip(x, y)]


def w(data, a, b):
    return ratios(data, a, b, "wall_ns")


def change(data, prefix):
    def r(h):
        return w(data, prefix + "3c1" + h, prefix + "2c2" + h)

    return divide(r("H"), r(""))


print("arm median cluster_95_lo cluster_95_hi first reverse")
for label in ["primary", "confirm2"]:
    d = rounds(label)
    for b in d:
        if b != "prefix":
            report("prefix/" + b, w(d, "prefix", b))
for label in ["slots", "reallocate", "replicate"]:
    d = rounds(label)
    for a, b in [("d3c1", "d2c2"), ("d3c1H", "d2c2H"), ("d3c1H", "d3c2H")]:
        report(a + "/" + b, w(d, a, b))
    report("pool_interaction", change(d, "d"))
    if label == "replicate":
        report("open_interaction", change(d, "o"))
        report(
            "pool_interaction/open_interaction", divide(change(d, "d"), change(d, "o"))
        )
        for b in ("o3c1H", "o3c2H"):
            report("d3c1H/" + b, w(d, "d3c1H", b))
