"""Paired ratios. Exact paired empirical percentile bootstrap of an odd-sample median."""

import csv
import math
import sys
from pathlib import Path
from statistics import median


def interval(points):
    s = sorted(points)
    n = len(s)
    assert n % 2 == 1

    def cdf(i):
        # Median of n independent bootstrap draws <= s[i-1] iff at
        # least half of them have ranks in the first i (ties coalesce).
        return sum(
            math.comb(n, j) * i**j * (n - i) ** (n - j)
            for j in range(n // 2 + 1, n + 1)
        )

    def q(a):
        return next(x for i, x in enumerate(s, 1) if 40 * cdf(i) >= a * n**n)

    return median(s), q(1), q(39)


def read(path):
    with path.open() as f:
        return list(csv.DictReader(f, delimiter="\t"))


def score(base, modes="SCT", routes=("seq", "w3", "d8"), n=9):
    obs = read(base / "observations.tsv")
    checks = read(base / "check.tsv")
    ref = {(r["mode"], r["route"]): r for r in checks}
    assert len(ref) == len(checks) == len(modes) * len(routes)
    trials = {(r["mode"], r["route"], int(r["round"])): r for r in obs}
    assert len(trials) == len(obs) == n * len(checks)
    print(
        "route\tmode\twall_ms\tticks\thwm_KiB\tmax_tape_B\tmedian_over_C\tlo\thi\tmedian_over_S\tslo\tshi\tcpu_over_C\trss_over_C\twins_C"
    )
    for route in routes:

        def get(mode):
            rows = [trials[mode, route, r] for r in range(1, n + 1)]
            c = ref[mode, route]
            for k in range(len(modes)):
                assert sum(int(row["order"]) == k for row in rows) == n // len(modes)
            for row in [c, *rows]:
                assert (row["bytes"], row["blocks"], row["fold"]) == (
                    "838800784",
                    "1724",
                    "2207528678264994632",
                )
                assert all(
                    row[k] == ref["C", route][k] for k in ("workers", "lazy", "window")
                )
                if mode != "S":
                    assert row["calls"] == ref["C", route]["calls"]
                assert all(row[k] == c[k] for k in ("tours", "visits", "calls"))
                if mode == "C":
                    assert row["tours"] == "0"
                if mode in ("T", "L") and int(row["calls"]) > 0:
                    assert int(row["visits"]) > 0
                if route in ("seq", "w3") and mode != "S":
                    assert int(row["calls"]) > 0
                assert (
                    float(row["ms"]) > 0
                    and int(row["ticks"]) > 0
                    and int(row["hwm"]) > 0
                )
            return rows

        data = {a: get(a) for a in modes}
        for mode in modes:

            def values(x, k):
                return [float(r[k]) for r in data[x]]

            def ratios(den, k="ms"):
                return [
                    x / y for x, y in zip(values(mode, k), values(den, k), strict=True)
                ]

            print(
                route,
                mode,
                round(median(values(mode, "ms")), 4),
                int(median(values(mode, "ticks"))),
                int(median(values(mode, "hwm"))),
                int(max(values(mode, "capacity"))),
                *[
                    f"{n:.5f}"
                    for n in (
                        *interval(ratios("C")),
                        *interval(ratios("S")),
                        median(ratios("C", "ticks")),
                        median(ratios("C", "hwm")),
                    )
                ],
                sum(t < 1 for t in ratios("C")),
                sep="\t",
            )


if __name__ == "__main__":
    score(Path(sys.argv[1]), *sys.argv[2:])
