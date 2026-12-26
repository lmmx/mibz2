#!/usr/bin/env python3
"""Order-averaged accounting of fresh and repeated output, with full round matching."""

import itertools
import math

import lifetime as m

PARTS = ["A", "S", "W", "R"]
COMBINED = ["ASW", "minority_check", "S-A", "S-W"]
METRICS = ["t", "c", "h", "u", "k", "faults"]


def difference(x, y):
    return {k: x[k] - y[k] for k in METRICS}


def sum_rows(*xs, weight=1):
    return {k: weight * math.fsum(row[k] for row in xs) for k in METRICS}


def agree(x, y):
    assert all(abs(x[k] - y[k]) < 1e-8 for k in METRICS)


def shares(rows):
    delta = m.contrasts(rows)
    s = sum_rows(delta["0-S"], delta["W-SW"], weight=0.5)
    w = sum_rows(delta["0-W"], delta["S-SW"], weight=0.5)
    a = delta["api-0"]
    r = rows["SW"]
    agree(sum_rows(s, w), difference(rows["0"], rows["SW"]))
    combined = sum_rows(a, s, w)
    agree(combined, difference(rows["api"], r))
    result = {
        "api": rows["api"],
        "A": a,
        "S": s,
        "W": w,
        "R": r,
        "ASW": combined,
        "minority_check": difference(combined, r),
        "S-A": difference(s, a),
        "S-W": difference(s, w),
    }
    agree(result["api"], sum_rows(*(result[k] for k in PARTS)))
    for row in result.values():
        assert abs(row["t"] - row["h"] - row["c"]) < 1e-8
        assert abs(row["c"] - row["u"] - row["k"]) < 1e-8
    return result


def one(build, name, stage, records):
    data = []
    info = [build, "x4" if name == m.l.X else "distinct1200", stage]
    for i in range(m.ROUNDS[build]):
        rows = {a: m.metric(records[build, name, i, a], stage) for a in m.ROLES}
        data.append(shares(rows))
    means = {}
    endpoints = {}
    for label in ["api"] + PARTS + COMBINED:
        stats = {k: m.interval([row[label][k] for row in data]) for k in METRICS}
        means[label] = {k: t[0] for k, t in stats.items()}
        endpoints[label] = {k: t[1] for k, t in stats.items()}
        values = []
        for k in METRICS:
            values.extend(stats[k] if k in ("t", "c", "h") else stats[k][:1])
        m.l.fmt(*info, label, *values)
    agree(means["api"], sum_rows(*(means[label] for label in PARTS)))
    h, r = means["api"]["h"], means["R"]["h"]
    assert h > 0
    neg = sum(x["R"]["h"] < 0 for x in data)
    more = sum(x["R"]["h"] > x["api"]["h"] for x in data)
    print("share", *info, f"{(h - r) / h:.5f}", neg, more, len(data))
    for label in [*PARTS[:3], "ASW"]:
        row = means[label]
        if row["h"] > 0 and row["t"] < 0:
            print("H_down_T_up", *info, label, f"{row['h']:.4f}", f"{row['t']:.4f}")
    if stage == "first":
        forecasts = {
            "S_largest": means["S"]["h"] > max(means[a]["h"] for a in ("A", "W")),
            "S-A_lower": endpoints["S-A"]["h"] > 0,
            "S-W_lower": endpoints["S-W"]["h"] > 0,
            "W_H_positive": means["W"]["h"] > 0,
            "W_cost": means["W"]["c"] < 0,
            "R_positive": r > 0,
            "ASW_majority": means["ASW"]["h"] > r,
            "majority_lower": endpoints["minority_check"]["h"] > 0,
        }
        if name == m.l.X:
            forecasts.update(
                S_band=1.8 <= means["S"]["h"] <= 2.1,
                R_band=1.4 <= r <= 2.1,
                ASW_saving_lower=endpoints["ASW"]["t"] < 1,
            )
    else:
        forecasts = {
            "S_H_positive": means["S"]["h"] > 0,
            "W_H_positive": means["W"]["h"] > 0,
            "small_A": abs(means["A"]["h"]) < 0.6,
        }
    for test, ok in forecasts.items():
        if not ok:
            print("forecast miss", *info, test)
    return list(forecasts.values())


if __name__ == "__main__":
    assert __debug__
    records = m.verify()
    print("layout file phase term T lo hi C lo hi H lo hi U K faults")
    print("share layout file phase ratio R_negative R_gt_api n")
    print("minority_check = ASW - R, positive if R is the smaller component of H")
    print("H_down_T_up layout file phase term H_reduction T_reduction")
    tests = []
    for build, name, stage in itertools.product(m.ROUNDS, m.GRID, ("first", "repeat")):
        tests.extend(one(build, name, stage, records))
    print("forecasts", sum(tests), "/", len(tests))
