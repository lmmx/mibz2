#!/usr/bin/env python3
import sys
from statistics import median
import csv


def stats(data):
    n = len(set(r["arm"] for r in data))
    assert len(data) % n == 0
    rounds = [{r["arm"]: r for r in data[s : s + n]} for s in range(n, len(data), n)]
    assert all(len(z) == n for z in rounds)

    def price(r, c="wall_ns"):
        return int(r[c]) / 1e6

    den = [price(z["N"]) for z in rounds]

    def summary(x):
        l = sorted(x)
        return " ".join(f"{z:.5f}" for z in [median(x), l[2], l[-3]])

    print("rounds", len(rounds), "median third third-last")
    for k in sorted(rounds[0]):
        rs = [z[k] for z in rounds]
        cols = {
            c: [price(r, c) for r in rs] for c in ("wall_ns", "build_ns", "walk_ns")
        }
        cols["rest"] = [t - a - b for t, a, b in zip(*cols.values())]
        for key, x in cols.items():
            if k == "N" and key != "wall_ns":
                continue
            print(
                k,
                key,
                "ms",
                summary(x),
                "ratio",
                summary([t / y for t, y in zip(x, den)]),
            )
    if "A" in rounds[0] and "M" in rounds[0]:
        print("M-A wall ms", summary([price(z["M"]) - price(z["A"]) for z in rounds]))
    for k in sorted(rounds[0]):
        rs = [z[k] for z in rounds]
        print(
            k,
            [
                sorted(set(r[f] for r in rs))
                for f in ("words", "receipts", "bits", "runs", "hash")
            ],
        )


if __name__ == "__main__":
    for a in sys.argv[1:]:
        rows = list(csv.DictReader(open(a), delimiter=" "))
        print(a, "".join(r["arm"] for r in rows))
        stats(rows)
