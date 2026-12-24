#!/usr/bin/env python3
"""The general dispatch rule against the older route, paired by round: `ab run`'s records of
`ARM+general` and `ARM+older` arms (examples/ab.rs `route_of`), each cell's ratio of wall
times general / older as the geometric mean of the rounds' ratios with a 95% t interval on
their logarithms, and whether the outputs' hashes agree.

    python3 bench/general_dispatch.py RUNS.jsonl [RUNS.jsonl ...] > summary.md

A diagnostic for owner direction 17 December 2026 (docs/journal/decisions.md): it reports,
it does not judge, and nothing here changes a threshold."""

import json
import math
import sys
from collections import defaultdict

# two-sided 95% Student t quantiles by degrees of freedom (larger: the normal's)
T95 = {
    1: 12.706,
    2: 4.303,
    3: 3.182,
    4: 2.776,
    5: 2.571,
    6: 2.447,
    7: 2.365,
    8: 2.306,
    9: 2.262,
    10: 2.228,
    12: 2.179,
    15: 2.131,
    20: 2.086,
    25: 2.060,
    30: 2.042,
    40: 2.021,
    60: 2.000,
    120: 1.980,
}


def t95(df):
    keys = sorted(k for k in T95 if k <= df)
    return T95[keys[-1]] if keys else T95[1]


def main(paths):
    cells = defaultdict(dict)  # (base, corpus, threads, cpus) -> {round: {route: rec}}
    for p in paths:
        for line in open(p):
            r = json.loads(line)
            arm = r.get("arm", "")
            for route in ("general", "older"):
                if arm.endswith("+" + route):
                    key = (arm[: -len(route) - 1], r.get("corpus"), r.get("threads"), r.get("cpus"))
                    cells[key].setdefault(r.get("round"), {})[route] = r
    print(
        "| arm | corpus | threads | CPUs | rounds | general / older wall | 95% interval | hashes |"
    )
    print("|---|---|---|---|---|---|---|---|")
    for key in sorted(cells, key=lambda k: tuple(str(x) for x in k)):
        logs, same = [], True
        for pair in cells[key].values():
            g, o = pair.get("general"), pair.get("older")
            if not g or not o or g.get("err") or o.get("err"):
                continue
            same &= g.get("hash") == o.get("hash")
            logs.append(math.log(g["wall"] / o["wall"]))
        n = len(logs)
        if n < 2:
            continue
        mean = sum(logs) / n
        sd = math.sqrt(sum((x - mean) ** 2 for x in logs) / (n - 1))
        half = t95(n - 1) * sd / math.sqrt(n)
        base, corpus, threads, cpus = key
        print(
            f"| {base} | {corpus} | {threads} | {cpus or 'all'} | {n} | {math.exp(mean):.4f} "
            f"| [{math.exp(mean - half):.4f}, {math.exp(mean + half):.4f}] | {'same' if same else 'DIFFER'} |"
        )


if __name__ == "__main__":
    main(sys.argv[1:])
