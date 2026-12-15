"""Read raw fresh-Vec trials. Fixed seed resamples whole repetitions."""

import csv
import os
import random
import statistics as st
import sys
from pathlib import Path

here = Path(__file__).resolve().parent
results = Path(os.environ.get("BORROWED_RESULTS", here / "data"))


def load(label):
    table = {}
    with (results / (label + ".tsv")).open() as f:
        for row in csv.DictReader(f, delimiter="\t"):
            values = table.setdefault(row["arm"], [])
            assert int(row["round"]) == len(values)
            values.append(row)
    assert len(set(map(len, table.values()))) == 1
    assert len({x["bytes"] for rows in table.values() for x in rows}) == 1
    return table


def score(label, candidate, *controls):
    data = load(label)
    a = data[candidate]
    n = len(a)
    rng = random.Random(3200)
    draws = [rng.choices(range(n), k=n) for _ in range(10_000)]
    print(label, candidate, n, "pool", sum(row["pool"] == "true" for row in a))
    for b in [candidate, *controls]:
        print(
            b,
            "wall ms,process ms,rss KiB",
            *[
                round(st.median(float(v[k]) for v in data[b]) / q, 4)
                for k, q in [("wall_ns", 1e6), ("process_us", 1e3), ("hwm_kib", 1)]
            ],
        )
    for b in controls:

        def ratios(k, b=b):
            return [float(x[k]) / float(y[k]) for x, y in zip(a, data[b])]

        w = ratios("wall_ns")
        boot = sorted(st.median(w[i] for i in draw) for draw in draws)
        print(
            candidate,
            b,
            round(st.median(w), 5),
            round(boot[249], 5),
            round(boot[9749], 5),
            sum(r < 1 for r in w),
            *[round(st.median(ratios(k)), 5) for k in ("process_us", "hwm_kib")],
        )


if __name__ == "__main__":
    score(*sys.argv[1:])
