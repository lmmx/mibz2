#!/usr/bin/env python3
"""Test whether excess system CPU persisted on warm output in two archived studies."""

from collections import Counter
from itertools import product
from statistics import fmean
from typing import NamedTuple

import dram
import lifetime
import paced

PRIMARY = (10, "shared", paced.PACE)
PAIRS = [("0", "B"), ("SW", "BSW")]


class Charge(NamedTuple):
    """Worker milliseconds including all workers. K and U are process usage fields."""

    faults: float
    k: float
    u: float
    h: float

    def __sub__(self, rhs):
        """Allow signed differences between roles and between phases."""
        return Charge(*(a - b for a, b in zip(self, rhs, strict=True)))

    @property
    def total(self):
        """Copies of elapsed wall, one per worker, less any simulated pacing."""
        return self.k + self.u + self.h

    def per(self):
        """Convert the charges to microseconds per differential minor fault."""
        assert self.faults > 0
        return Charge(1, *(v * 1000 / self.faults for v in self[1:]))

    def above(self, price):
        """Three signed residuals above the reference for this many faults."""
        assert price.faults == 1
        q = self - Charge(self.faults, *(v * self.faults / 1000 for v in price[1:]))
        assert q.faults == 0 and abs(q.total - self.total + self.faults * price.total / 1000) < 1e-8
        return q


def avg(vals):
    """One aggregate per matched set. Do not average rates."""
    return Charge(*map(fmean, zip(*vals, strict=True)))


def line(label, *values):
    """Keep enough precision for the price sensitivity calculations."""
    print(label, *(f"{v:.6f}" if isinstance(v, float) else str(v) for v in values))


def control(z):
    """Use only the two process readings on either side of elapsed time."""
    insitu = z["mode"] == "insitu"
    n, s, t = (z["threads"], 0, z["call_us"]) if insitu else (z["w"], z["spin_us"], z["wall_us"])
    k, u = z["st_us"], z["ut_us"]
    assert all(isinstance(x, int) and x >= 0 for x in [z["minflt"], k, u, t, s])
    r = Charge(z["minflt"], k / 1000, (u - s) / 1000, (n * t - k - u) / 1000)
    assert abs(r.total - (n * t - s) / 1000) < 1e-8
    return r


def calibration(data):
    """Read every width, reporting individual-rate extrema as sensitivity values."""
    print("rates W map pace dF k u h sum min_k max_k in us per fault")
    rates = {}
    for key in product(dram.SWEEP, paced.MAPS, paced.RATES):
        w, m, r = key
        fresh, populated = [data.t[dram.old.cell(w, m, p, r)] for p in paced.STATES]
        delt = [control(a) - control(b) for a, b in zip(fresh, populated, strict=True)]
        assert len(delt) == 7 and all(c.faults > 0 for c in delt)
        a = avg(delt)
        q = a.per()
        kv = [c.per().k for c in delt]
        line("rate", *key, a.faults, *q[1:], q.total, min(kv), max(kv))
        rates[key] = q, min(kv), max(kv), delt
    price, least, most, diffs = rates[PRIMARY]
    print("control rep dF dK dU_without_simulation dH ten_dT_without_simulation (worker ms)")
    for i, d in enumerate(diffs):
        line("control", i, *d, d.total)
    real = [control(z) for z in data.t["insitu-10"]]
    assert len(real) == 7
    print("insitu rep faults K U H ten_T K_residue at_min_k at_max_k (worker ms)")
    for i, r in [*enumerate(real), ("mean", avg(real))]:
        line("insitu", i, *r, r.total, r.above(price).k, *sensitivity(r, least, most))
    return price, least, most, avg(real).above(price).k


def sensitivity(d, least, most):
    """Endpoint order corresponds to k, even for a negative difference in faults."""
    return (d.k - least * d.faults / 1000, d.k - most * d.faults / 1000)


def usage(record, phase):
    """Recover totals from the same calls as the prior matched analysis."""
    row = lifetime.metric(record, phase)
    d = Charge(row["faults"], *(row[f] * 10 for f in "kuh"))
    assert abs(d.total - row["t"] * 10) < 1e-8
    calls = record["calls"][:1] if phase == "first" else record["calls"][1:]
    assert abs(d.k - fmean(c["sys_ms"] for c in calls)) < 1e-8
    assert abs(d.u - fmean(c["user_ms"] for c in calls)) < 1e-8
    return d


def paired(records, layout, file, arms):
    """Create first, repeat and repeat-minus-first observations within each round."""
    cases = {k: [] for k in ("first", "repeat", "change")}
    for rnd in range(lifetime.ROUNDS[layout]):
        for phase in ("first", "repeat"):
            pair = [usage(records[layout, file, rnd, arm], phase) for arm in arms]
            cases[phase].append(pair)
        cases["change"].append(
            [r - f for r, f in zip(cases["repeat"][-1], cases["first"][-1], strict=True)]
        )
    return cases


def describe(label, rows, price, least, most):
    """Contrast matched observations before forming paired intervals."""
    a, b = map(avg, zip(*rows, strict=True))
    d = a - b
    residuals = [(left - right).above(price) for left, right in rows]
    mean = d.above(price)
    for x, y in zip(mean, avg(residuals), strict=True):
        assert abs(x - y) < 1e-8
    line("delta " + label, *d, d.total / 10, a.above(price).k, b.above(price).k)
    limits = [
        lifetime.interval([getattr(c, key) for c in residuals]) for key in ("k", "u", "h", "total")
    ]
    line("excess " + label, *(v for interval in limits for v in interval))
    ext = sensitivity(d, least, most)
    line("edges " + label, *ext, "positive_rounds", sum(r.k > 0 for r in residuals))
    return d, mean, a.above(price).k, limits[0][1], min(ext)


def main():
    """Evaluate the conditional forecasts including the cold comparisons."""
    assert __debug__
    data, _ = dram.records()
    records = lifetime.verify()
    price, least, most, real = calibration(data)
    tests = Counter()

    def check(name, ok):
        tests[name, "met" if ok else "miss"] += 1

    check("k", 0.8 <= price.k <= 1.0)
    check("u", -0.35 <= price.u <= -0.12)
    check("total", 0.55 <= price.total <= 0.70)
    check("real", 35 <= real <= 70)
    print("delta layout input pair phase dF dK dU dH dT residual_K_left residual_K_right")
    print(
        "excess layout input pair phase dK_above dU_above dH_above 10dT_above, each mean and 95% interval"
    )
    print("edges layout input pair phase residual_K_difference_at_min_k at_max_k")
    print("repeat layout input pair share_K offset_by_U wall_above_ms break_even_k_us")
    for layout, file, arms in product(lifetime.ROUNDS, lifetime.GRID, PAIRS):
        x4 = file == lifetime.l.X
        label = f"{layout} {'x4' if x4 else 'distinct1200'} {'-'.join(arms)}"
        phases = paired(records, layout, file, arms)
        stats = {
            k: describe(label + " " + k, rows, price, least, most) for k, rows in phases.items()
        }
        first, change = stats["first"][1], stats["change"][1]
        d, m, baseline, lo, edge = stats["repeat"]
        assert abs(m.k - first.k - change.k) < 1e-8
        assert abs(m.u - first.u - change.u) < 1e-8
        assert abs(m.total - first.total - change.total) < 1e-8
        assert d.faults > 0 and m.k != 0 and baseline != 0
        line("repeat " + label, m.k / baseline, -m.u / m.k, m.total / 10, d.per().k)
        check("first", abs(first.k) < 10)
        check("change", change.k > 0)
        check("majority", baseline > 0 and m.k > baseline / 2)
        if x4:
            check("x4_kernel", 30 <= m.k <= 65)
            check("x4_interval", lo > 0)
            check("x4_endpoints", edge > 0)
            check("x4_user", m.u < 0)
            check("x4_offset", -m.u >= 0.4 * m.k)
            check("x4_wall", abs(m.total / 10) < 3.5)
        else:
            check("distinct_positive", m.k > 0)
    for (label, outcome), n in sorted(tests.items()):
        print("decision", label, outcome, n)


if __name__ == "__main__":
    main()
