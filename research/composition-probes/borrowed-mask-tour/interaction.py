"""Whole-trial contrasts including placement and page-fault controls."""

import random
import statistics as stats

from score import load


def ratios(table, a, b, column):
    return [int(x[column]) / int(y[column]) for x, y in zip(table[a], table[b])]


def interval(values):
    rng = random.Random(3200)
    sample = sorted(
        stats.median(rng.choices(values, k=len(values))) for _ in range(10_000)
    )
    return (stats.median(values), sample[249], sample[9749], sum(x < 1 for x in values))


def interaction(table, a, b, c, d):
    x = ratios(table, a, b, "wall_ns")
    y = ratios(table, c, d, "wall_ns")
    v = [i / j for i, j in zip(x, y)]
    print(f"({a}/{b})/({c}/{d})", *fmt(interval(v)))


def fmt(v):
    return [round(x, 5) for x in v]


def pages(label, arms):
    print(label, "arm paired_wall lower upper wins cpu rss minflt")
    data = load(label)
    for arm in arms:
        hinted = arm + "H"
        assert all(x["pool"] == y["pool"] for x, y in zip(data[arm], data[hinted]))
        print(
            arm,
            *fmt(interval(ratios(data, hinted, arm, "wall_ns"))),
            *fmt(
                stats.median(ratios(data, hinted, arm, j))
                for j in ("process_us", "hwm_kib", "minflt")
            ),
        )
        for m in [arm, hinted]:
            obs = data[m]
            print(
                m,
                "median wall/user/sys ms, faults, MiB",
                *fmt(
                    stats.median(int(r[k]) for r in obs) / q
                    for k, q in [
                        ("wall_ns", 1e6),
                        ("user_us", 1e3),
                        ("system_us", 1e3),
                        ("minflt", 1),
                        ("hwm_kib", 1024),
                    ]
                ),
            )
    return data


if __name__ == "__main__":
    interaction(load("equal"), "base", "base0", "open", "open0")
    p = pages("pages", ["plain", "stream", "open", "prefix"])
    interaction(p, "prefixH", "openH", "prefix", "open")
    s = pages("slots", ["d2c2", "d3c1", "d3c2", "open"])
    interaction(s, "d3c1H", "d2c2H", "d3c1", "d2c2")
