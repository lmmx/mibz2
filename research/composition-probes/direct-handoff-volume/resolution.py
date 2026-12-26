#!/usr/bin/env python3
"""Resolve a fixed-hurdle question on previously checked paired APIs."""

import math
import itertools
from statistics import covariance, fmean, stdev, variance, geometric_mean

import boundary as b
import caller
import occupancy
import ledger as l

POINTS = (0.9912, 0.9963, 0.9969)
N = 12


def series():
    caller.source()
    blocks = list(occupancy.read())
    assert len(blocks) == 48
    cells = b.archive(b.references())
    # The original archived verdict scored child wall. Verify those endpoints before the API split.
    for name in (b.W, b.X):
        groups = []
        for req in (10, 20):
            subset = [r for r in blocks if r["corpus"] == name and r["threads"] == req]
            l.check_grid(subset, N)
            groups.append(sorted(subset, key=lambda r: r["round"]))
        yield "release_20/10", name, list(zip(*groups, strict=True))
    for (layout, t, name), cell in cells.items():
        if name in b.MAIN:
            yield layout + "_" + str(t), name, [(cell[i][b.B], cell[i][b.S]) for i in b.ROUNDS]


def spread(pairs, key):
    base = [x[key] for x, y in pairs]
    side = [y[key] for x, y in pairs]
    assert len(base) == len(side) == N
    d = [math.log(z / a) for a, z in zip(base, side, strict=True)]
    s = stdev(d)
    half = 2.2009851601 * s / math.sqrt(N)
    geo, low, high = b.paired_ratio_ci(side, base)
    assert math.isclose(geo, math.exp(fmean(d))) and math.isclose(low / geo, math.exp(-half))
    assert math.isclose(high / geo, math.exp(half))
    return d, geometric_mean(base) * 1e3, s, half, geo, low, high


def fraction(z, lo, hi):
    """Extrema of covariance(z,x)/variance(z) over the given coordinate box."""
    assert all(a <= b for a, b in zip(lo, hi, strict=True))
    c = [v - fmean(z) for v in z]
    den = math.fsum(w * w for w in c)
    assert den > 0
    y = [(w * a, w * b) for w, a, b in zip(c, lo, hi, strict=True)]
    return tuple(math.fsum(fn(t) for t in y) / den for fn in (min, max))


def fixtures():
    z = [-0.1, 0.4, 0.3, -0.9, 0.25]
    lft = [-2, 0, 0.1, 0.5, 1.0]
    rgt = [1, 3, 0.1, 1.0, 2.0]
    results = [
        covariance(z, x) / variance(z) for x in itertools.product(*zip(lft, rgt, strict=True))
    ]
    assert all(
        math.isclose(a, b)
        for a, b in zip(fraction(z, lft, rgt), (min(results), max(results)), strict=True)
    )
    assert all(math.isclose(v, 1.0) for v in fraction(z, z, z))
    assert math.isclose(fraction(z, [-v for v in z], [-v for v in z])[1], -1.0)


def attribution(pairs, d):
    rows = []
    for (a, side), v in zip(pairs, d, strict=True):
        base = b.quantities(a)
        x = b.diffs(b.quantities(side), base)
        k = v / x["t"] if x["t"] else 1 / base["t"]
        assert k > 0 and abs(v - k * (x["cpu"] + x["hole"])) < 1e-12
        rows.append(tuple(k * x[key] for key in ("cpu", "hole", "clow", "chigh", "slow", "shigh")))
    c, h, cl, ch, sl, sh = zip(*rows, strict=True)
    q, r = (covariance(d, s) / variance(d) for s in (c, h))
    assert math.isclose(q + r, 1.0, abs_tol=1e-10) and math.isclose(
        q, fraction(d, c, c)[0], abs_tol=1e-10
    )
    lo, hi = fraction(d, cl, ch)
    stress_lo, stress_hi = fraction(d, sl, sh)
    assert stress_lo <= lo <= hi <= stress_hi
    return q, r, lo, hi, stress_lo, stress_hi


def main():
    assert __debug__
    fixtures()
    records = list(series())
    assert len(records) == 12
    print(
        "pair input control_geo_ms ratio low high sd_log child_sd_log hurdle_pct child_hurdle_pct hurdle_ms hypothetical_upper_S T D proxy_CPU proxy_hole CPU_low high stress_low high"
    )
    rows = []
    for tag, name, pairs in records:
        d, control, sd, h, g, lo, hi = spread(pairs, "api_s")
        _, _, sc, hc, *_ = spread(pairs, "wall")
        costs = attribution(pairs, d)
        bar = -math.expm1(-h)
        upper = [p * math.exp(h) for p in POINTS]
        vals = [
            control,
            g,
            lo,
            hi,
            sd,
            sc,
            100 * bar,
            -100 * math.expm1(-hc),
            control * bar,
            *upper,
            *costs,
        ]
        print(tag, name, *(f"{v:.6f}" for v in vals))
        if name == b.X:
            rows.append((bar, *costs))
    assert len(rows) == 4
    for p in POINTS:
        print("hurdle greater than priced reduction", p, sum(bar > 1 - p for bar, *_ in rows), "/4")
    for j, label in [(1, "proxy"), (3, "nominal_lower"), (5, "stress_lower")]:
        print("CPU majority", label, sum(r[j] > 0.5 for r in rows), "/4")


if __name__ == "__main__":
    main()
