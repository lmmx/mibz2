"""Bounded differential checks against an independent stable-sort reference."""

import hashlib
import itertools
import json
import random
from collections import Counter
from pathlib import Path

from quotient import MAX_ROWS, build

ROOT = Path(__file__).resolve().parent


def rle(column):
    return [(symbol, len(list(group))) for symbol, group in itertools.groupby(column)]


def dense(column):
    # Stable sorting indexes gives FL directly, independently of counting sort.
    fl = sorted(range(len(column)), key=lambda row: column[row])
    lf = [0] * len(column)
    for source, target in enumerate(fl):
        lf[target] = source
    return lf, fl


def cycles(permutation):
    seen = set()
    lengths = []
    for start in range(len(permutation)):
        if start in seen:
            continue
        row, length = start, 0
        while row not in seen:
            seen.add(row)
            length += 1
            row = permutation[row]
        assert row == start
        lengths.append(length)
    return Counter(lengths)


def emit(column, fl, mark):
    out = bytearray()
    for _ in column:
        mark = fl[mark]
        out.append(column[mark])
    return bytes(out)


def divisors(n):
    return [q for q in range(1, n + 1) if n % q == 0]


def check(column, all_marks, totals):
    runs = rle(column)
    maximal = build(runs)
    lf, fl = dense(column)
    totals["columns"] += 1
    totals["nontrivial_maximal"] += maximal.divisor > 1
    # Maximality: aligned groups are constant iff q divides every run.
    for q in divisors(len(column)):
        aligned = all(
            len(set(column[start : start + q])) == 1
            for start in range(0, len(column), q)
        )
        assert aligned == (maximal.divisor % q == 0)
        totals["maximality_checks"] += 1
    for q in divisors(maximal.divisor):
        product = build(runs, q)
        assert product.last == bytes(column[::q])
        for row in range(len(column)):
            assert product.forward(row) == fl[row]
            assert product.backward(row) == lf[row]
            assert product.label(row) == column[fl[row]]
            assert product.forward(product.backward(row)) == row
            totals["coordinate_rows"] += 1
        expected = Counter({length: count * q for length, count in cycles(product.fl).items()})
        assert cycles(fl) == expected
        totals["cycle_checks"] += 1
        marks = range(len(column)) if all_marks else sorted({0, len(column) // 2, len(column) - 1})
        for mark in marks:
            assert product.emit(mark) == emit(column, fl, mark)
            totals["marked_outputs"] += 1


def invalid_cases():
    cases = [
        ([], None), ([(0, 0)], None), ([(0, -1)], None),
        ([(0, True)], None), ([(0, 1.5)], None), ([(256, 1)], None),
        ([(-1, 1)], None), ([(True, 1)], None), ([(0, 1), (0, 2)], None),
        ([(0, MAX_ROWS), (1, 1)], None), ([(0, MAX_ROWS + 1)], None),
        ([(0, 4)], 0), ([(0, 4)], -1), ([(0, 4)], 3),
        ([(0, 4)], True), ([(0, 4)], 2.0),
    ]
    for runs, q in cases:
        try:
            build(runs, q)
        except ValueError:
            continue
        raise AssertionError((runs, q))
    product = build([(0, 2), (1, 2)])
    rows = [-1, 4, True, 1.5]
    for row in rows:
        for operation in (product.forward, product.backward, product.label, product.emit):
            try:
                operation(row)
            except ValueError:
                continue
            raise AssertionError(row)
    return len(cases) + 4 * len(rows)


def main():
    totals = Counter()
    groups = {}
    for alphabet, maximum in ((2, 12), (3, 8)):
        before = totals.copy()
        for n in range(1, maximum + 1):
            for column in itertools.product(range(alphabet), repeat=n):
                check(column, True, totals)
        groups[f"alphabet_{alphabet}_through_{maximum}"] = dict(totals - before)
    before = totals.copy()
    for n in range(1, 8):
        for base in itertools.product(range(2), repeat=n):
            for q in (2, 3, 5):
                check(tuple(symbol for symbol in base for _ in range(q)), True, totals)
    groups["expanded_binary"] = dict(totals - before)
    before = totals.copy()
    rng = random.Random(20261202)
    for _ in range(300):
        base = [rng.randrange(8) for _ in range(rng.randrange(1, 129))]
        q = rng.randrange(2, 18)
        check(tuple(symbol for symbol in base for _ in range(q)), False, totals)
    groups["expanded_random"] = dict(totals - before)
    histogram = (0, 1, 0, 1)
    histogram_product = build(rle(histogram))
    assert histogram_product.divisor == 1 and Counter(histogram) == {0: 2, 1: 2}
    short_cycle = (0, 1, 0)
    short_product = build(rle(short_cycle))
    assert short_product.divisor == 1 and short_product.emit(0) == bytes(3)
    artifacts = ("registration.md", "quotient.py", "verify.py")
    print(json.dumps({
        "verdict": "PASS", "groups": groups, "totals": dict(totals),
        "invalid_rejections": invalid_cases(), "seed": 20261202,
        "counterexamples": {
            "histogram_divisor_is_insufficient": {"L": histogram, "run_gcd": 1, "histogram_gcd": 2},
            "run_gcd_is_not_marked_period_detector": {"L": short_cycle, "mark": 0, "run_gcd": 1, "marked_period": 1},
        },
        "sha256": {name: hashlib.sha256((ROOT / name).read_bytes()).hexdigest() for name in artifacts},
    }, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
