#!/usr/bin/env python3
"""Influence of individual ordered samples on the archived pool-width contrasts."""

from collections import Counter
from fractions import Fraction as F
from itertools import product

from observer import emit, average
import pool_width as p


def differences(x, y):
    """Compare all choices without assuming common rounds across placements."""
    assert len(x) == len(y) == 12
    step = average(y) - average(x)
    left = [average(x[:i] + x[i + 1 :]) for i in range(12)]
    right = [average(y[:i] + y[i + 1 :]) for i in range(12)]
    one = [average(y) - a for a in left] + [b - average(x) for b in right]
    two = [b - a for a, b in product(left, right)]
    halves = [average(b) - average(a) for a, b in product((x[:6], x[6:]), (y[:6], y[6:]))]
    rows = [b - a for a, b in product(x, y)]
    assert (len(one), len(two), len(halves), len(rows)) == (24, 144, 4, 144)
    assert all(average(v) == step for v in [one, two, halves, rows])
    assert min(rows) <= min(halves) <= step <= max(halves) <= max(rows)
    assert min(two) <= min(one) <= step <= max(one) <= max(two)
    return step, one, two, halves, rows


def main():
    """Field-specific errors retain full-tick uncertainty on every individual comparison."""
    p.source()
    data = p.archive()
    print(
        "change layout corpus arm a b mean low1 high1 low5 high5 one two half solo above22 system system_low1 system_high1 system_low5 system_high5 min_faults delta_faults faults_per_worker"
    )
    print("interp layout corpus arm fault4 fault8 fault10 predicted8 signed_relative")
    count = Counter()
    failures = 0
    for layout, corpus, arm in product(p.ledger.BUILDS, p.WIKI, p.ARMS[2:]):
        k = layout, corpus, arm
        label = " ".join(k)

        def test(desc, ok):
            count[desc, "met" if ok else "miss"] += 1
            if not ok:
                print("miss", label, desc)

        def column(n, i):
            place = "1c_1t" if n == 1 else f"all_{n}t"
            return [F(v[i], 1 if i == 4 else p.MS) for v in data[k + (place,)]]

        f4, f8, f10 = [average(column(n, 4)) for n in (4, 8, 10)]
        pred = (f4 + 2 * f10) / 3
        error = (pred - f8) / f8
        emit("interp", label, f4, f8, f10, pred, error)
        x4 = corpus == p.WIKI[1]
        test("interp4" if x4 else "interp1", abs(error) * (100 if x4 else 20) < 1)
        pairs = [(4, 8), (4, 10), (8, 10)]
        if not x4:
            pairs.append((1, 10))
        for a, b in pairs:
            u, one, two, half, solo = differences(column(a, 1), column(b, 1))
            s = average(column(b, 2)) - average(column(a, 2))
            gain, _, _, _, faults = differences(column(a, 4), column(b, 4))
            above = sum(v > 22 for v in solo)
            emit(
                "change",
                label,
                a,
                b,
                u,
                u - 22,
                u + 22,
                u - 30,
                u + 30,
                min(one),
                min(two),
                min(half),
                min(solo),
                above,
                s,
                s - 22,
                s + 22,
                s - 30,
                s + 30,
                min(faults),
                gain,
                gain / (b - a),
            )
            if x4 and (a, b) == (4, 10):
                test("four", min(*one, *two, *half) > 22)
            if x4 and (a, b) == (8, 10):
                test("one", min(one) > 22)
                test("solo", 4 * above > len(solo))
                test("system", abs(s) <= 22)
                test("faults", min(faults) > 1400)
                failures += min(*two, *half) <= 22
    count["lost", "met" if failures else "miss"] += 1
    print("lost", failures)
    for k, v in sorted(count.items()):
        print("decision", *k, v)


if __name__ == "__main__":
    assert __debug__
    main()
