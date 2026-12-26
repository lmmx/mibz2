#!/usr/bin/env python3
"""Infer a range of logical stock from the two numbers the research meter retains."""

import argparse
from fractions import Fraction
from itertools import product
from pathlib import Path
from random import Random

import check as v

CATEGORIES = {
    "payload": v.payload,
    "tape": lambda r: r["tape"],
    "dictionary": lambda r: r["widths"] + r["slots"] + r["long"],
}


def validate(values):
    if not values or any(type(x) is not int or x < 0 for x in values):
        raise ValueError("positive number of nonnegative integer weights required")


def extremes(xs, count):
    ordered = sorted(xs)
    return sum(ordered[:count]), sum(ordered[len(xs) - count :])


def ceiling(y, stock, count, target):
    """Upper support with a sub-byte grid error relative to fractional selection."""
    if count == 0:
        return 0
    if count == len(stock):
        return sum(stock)
    # A change of 1 in the integer output outweighs any difference in
    # values at the two outer slopes. The active slopes on the convex
    # envelope are target minus a selected sum of outputs, bounded in
    # absolute value by total output. Search integer multiples of 1/q.
    q = sum(y) + 1
    stop = (max(stock) + 1) * q
    lo, hi = -stop, stop
    answer = q * sum(stock)
    pairs = list(zip(y, (value * q for value in stock), strict=True))
    while lo <= hi:
        b = (lo + hi) // 2
        top = sorted(((value - b * x, x) for x, value in pairs), reverse=True)[:count]
        z, picked = zip(*top, strict=True)
        answer = min(answer, b * target + sum(z))
        gap = target - sum(picked)
        if gap > 0:
            hi = b - 1
        elif gap < 0:
            lo = b + 1
        else:
            break
    return answer // q


def bounds(y, stock, count, target):
    validate(y)
    validate(stock)
    n = len(stock)
    if len(y) != n or type(count) is not int or not 0 <= count <= n:
        raise ValueError("unmatched lengths or owner count")
    first, last = extremes(y, count)
    if type(target) is not int or not first <= target <= last:
        raise ValueError("impossible aggregate output for this count")
    a, b = extremes(stock, count)
    best = min(b, ceiling(y, stock, count, target))
    other = ceiling(y, stock, n - count, sum(y) - target)
    worst = max(a, sum(stock) - other)
    if worst > best:
        raise ValueError("inconsistent aggregate measurements")
    return worst, best


def distance(stock, proxy):
    s, p = sum(stock), sum(proxy)
    assert len(stock) == len(proxy) and min(s, p) > 0
    diff = [x * p - y * s for x, y in zip(stock, proxy, strict=True)]
    mask = [i for i, r in enumerate(diff) if r > 0]
    total = sum(stock[i] for i in mask)
    approx = sum(proxy[i] for i in mask)
    tv = Fraction(sum(map(abs, diff)), 2 * p * s)
    assert tv == Fraction(total, s) - Fraction(approx, p)
    return tv, len(mask), total, approx


def minimum_half(y, stock):
    """Minimum stock for at least half the output, permitting a partial job."""
    need = Fraction(sum(y), 2)
    value = Fraction(0)
    for price, size in sorted((Fraction(x, z), z) for x, z in zip(stock, y, strict=True) if z):
        amount = min(size, need)
        value += amount * price
        need -= amount
        if not need:
            break
    assert not need
    return value


def selftest():
    data = [
        ([0], [0]),
        ([2], [4]),
        ([3, 5], [3, 3]),
        ([0, 0, 1], [0, 1, 0]),
        ([4, 4, 4, 4], [1, 2, 3, 4]),
        ([1, 1, 2, 2, 3], [2, 2, 1, 1, 3]),
        ([10**12, 10**12 - 1, 10**12 - 2], [10**12, 3, 1]),
        ([0, 2, 3, 5], [10, 5, 4, 3]),
        ([2, 3, 6], [9, 9, 8]),
    ]
    rng = Random(20261226)
    data += [
        ([rng.randrange(13) for _ in range(n)], [rng.randrange(17) for _ in range(n)])
        for n in range(1, 10)
        for _ in range(14)
    ]
    cases = invalid = 0
    for y, stock in data:
        n = len(y)
        total = sum(stock)
        half = minimum_half(y, stock)
        count_max = bytes_max = 0
        for mask in product([0, 1], repeat=n):
            c = sum(mask)
            d = sum(a * b for a, b in zip(y, mask, strict=True))
            actual = sum(a * b for a, b in zip(stock, mask, strict=True))
            lo, hi = bounds(y, stock, c, d)
            a, b = extremes(stock, c)
            assert a <= lo <= actual <= hi <= b
            assert d * 2 < sum(y) or actual >= half
            if total:
                count_max = max(count_max, abs(Fraction(c, n) - Fraction(actual, total)))
                if sum(y):
                    bytes_max = max(bytes_max, abs(Fraction(d, sum(y)) - Fraction(actual, total)))
            cases += 1
        if total:
            assert distance(stock, [1] * n)[0] == count_max
            if sum(y):
                assert distance(stock, y)[0] == bytes_max
        for c in range(n + 1):
            a, b = extremes(y, c)
            for d in (a - 1, b + 1):
                try:
                    bounds(y, stock, c, d)
                except ValueError:
                    invalid += 1
                else:
                    raise AssertionError("impossible observation accepted")
    for c, d in [(-1, 0), (2, 1), (1, 0.5), (0.0, 0), (True, 0)]:
        try:
            bounds([1], [1], c, d)
        except ValueError:
            invalid += 1
        else:
            raise AssertionError("bad cardinality or non-integral output")
    print(
        "exhaustive tiny witnesses",
        len(data),
        "instances",
        cases,
        "assignments",
        invalid,
        "rejections",
    )


def emit(*xs):
    print(*(f"{x:.7f}" if isinstance(x, float) else str(x) for x in xs))


def audit(records):
    emit(
        "proxy file kind denominator worst_share_error witness_jobs witness_stock witness_denominator"
    )
    emit("half file kind size_total minimum_stock_at_half_ceiling_bytes share")
    emit(
        "cut file kind numerator denominator jobs output known_stock min_count max_count min_joint max_joint span_share"
    )
    metrics = {}
    for name, rows in records.items():
        y = [r["len"] for r in rows]
        n = len(rows)
        for kind, read in CATEGORIES.items():
            stock = [read(r) for r in rows]
            total = sum(stock)
            if total == 0:
                emit("no_data", name, kind)
            else:
                for label, proxy in (("count", [1] * n), ("output", y)):
                    error, *proof = distance(stock, proxy)
                    emit("proxy", name, kind, label, float(error), *proof)
                    metrics[name, kind, label] = error
                half = minimum_half(y, stock)
                ceil = -(-half.numerator // half.denominator)
                emit("half", name, kind, total, ceil, float(half / total))
                metrics[name, kind, "half"] = half / total
            for u, t in [(1, 3), (1, 2), (2, 3)]:
                c = n * u // t
                d = sum(y[:c])
                actual = sum(stock[:c])
                a, b = extremes(stock, c)
                lo, hi = bounds(y, stock, c, d)
                assert 0 <= a <= lo <= actual <= hi <= b <= total
                span = Fraction(hi - lo, max(1, total))
                emit("cut", name, kind, u, t, c, d, actual, a, b, lo, hi, float(span))
                metrics[name, kind, u, t] = span, hi - lo, b - a
    return metrics


def forecasts(m):
    x, d = v.X4, v.DISTINCT
    p = "payload"
    test = [
        ("count_gt_35", m[x, p, "count"] > Fraction(35, 100)),
        ("output_lt_12", m[x, p, "output"] < Fraction(12, 100)),
        ("distinct_output_lt_25", m[d, p, "output"] < Fraction(1, 4)),
        ("half_minimum", m[x, p, "half"] >= Fraction(38, 100)),
        ("distinct_tape_wider", m[d, "tape", 1, 2][0] > m[x, "tape", 1, 2][0]),
    ]
    for name in (x, d):
        test.append(("output_better_" + name, m[name, p, "output"] < m[name, p, "count"]))
    for u, t in ((1, 3), (1, 2), (2, 3)):
        span, joint, count = m[x, p, u, t]
        test.extend(
            [
                (f"span_{u}_{t}", span < Fraction(1, 4)),
                (f"at_most_half_{u}_{t}", joint * 2 <= count),
            ]
        )
    for name, ok in test:
        print("forecast", name, "held" if ok else "miss")
    print("forecasts", sum(ok for _, ok in test), "/", len(test))


if __name__ == "__main__":
    assert __debug__
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("mode", choices=["test", "audit"])
    cli.add_argument("scratch", type=Path, nargs="?")
    a = cli.parse_args()
    selftest()
    if a.mode == "audit":
        if not a.scratch:
            cli.error("audit needs the original scratch root")
        sizes, records = v.report(a.scratch.resolve())
        v.check_cross_file(sizes, records)
        forecasts(audit(records))
