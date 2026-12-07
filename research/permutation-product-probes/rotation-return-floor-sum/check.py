"""Frozen differential falsifier. Writes deterministic JSON to stdout."""

from dataclasses import asdict, replace
import json
from math import gcd
import random

from rotation import Work, construct, count_below, floor_sum


def row_return(n, d, lo, hi, row):
    at = row
    for steps in range(1, n + 1):
        at = (at + d) % n
        if lo <= at < hi:
            return at, steps
    return None


def row_entry(n, d, lo, hi, row):
    if lo <= row < hi:
        return row, 0
    return row_return(n, d, lo, hi, row)


def certify(product):
    """Independent cover/image checks and direct return formulas, no base rows."""
    bands = product.bands
    assert bands[0].lo == product.lo and bands[-1].hi == product.hi
    assert all(a.hi == b.lo for a, b in zip(bands, bands[1:]))
    assert all(b.lo < b.hi and 1 <= b.steps <= product.n for b in bands)
    images = sorted((b.lo + b.shift, b.hi + b.shift) for b in bands)
    assert images[0][0] == product.lo and images[-1][1] == product.hi
    assert all(a[1] == b[0] for a, b in zip(images, images[1:]))
    for b in bands:
        for x in (b.lo, b.hi - 1):
            assert (x + b.steps * product.d) % product.n == x + b.shift
            # Arithmetic certificate of no earlier hit at both endpoints.
            z = x - product.lo
            assert count_below(b.steps - 1, product.n, product.d, z + product.d,
                               product.hi - product.lo) == 0
    assert len(bands) <= 3


def check_case(n, d, lo, hi, full_words):
    work = Work()
    p = construct(n, d, lo, hi, work=work)
    certify(p)
    reference = {}
    labelled_products = [replace(p, word=w) for w in (b"", b"Q", b"a\x00b")]
    for x in range(lo, hi):
        target, count = row_return(n, d, lo, hi, x)
        b = p.lookup(x)
        assert (target, count) == (x + b.shift, b.steps)
        reference[x] = target
        if full_words:
            for labelled in labelled_products:
                word = labelled.word
                # Complete return, truncated arc and several return boundaries.
                for budget in (0, max(0, count - 1), count, n + 2):
                    got = labelled.walk(x, budget)
                    at, emitted = x, bytearray()
                    for _ in range(budget):
                        emitted.extend(word)
                        at = (at + d) % n
                    assert got == (at, bytes(emitted))
    # Induced cycle order is exactly the original orbit restricted to anchors.
    unseen = set(reference)
    while unseen:
        start = min(unseen)
        actual, at = [], start
        while at not in actual:
            actual.append(at)
            unseen.remove(at)
            at = reference[at]
        assert at == start
        expected, at = [start], (start + d) % n
        while at != start:
            if lo <= at < hi:
                expected.append(at)
            at = (at + d) % n
        assert actual == expected
    for x in range(n):
        got = p.entry(x)
        pair = None if got is None else (got.destination, got.steps)
        assert pair == row_entry(n, d, lo, hi, x)
    return len(p.bands), work


def main():
    floor_cases = count_cases = cases = entry_cases = 0
    max_bands = 0
    # Complete bounded parameter grid, deliberately includes unreduced inputs.
    for modulus in range(1, 13):
        for slope in range(0, 17):
            for intercept in range(0, 17):
                for count in range(0, 9):
                    direct = sum((slope*i + intercept) // modulus for i in range(count))
                    assert floor_sum(count, modulus, slope, intercept) == direct
                    floor_cases += 1
                    for threshold in range(modulus + 1):
                        direct_count = sum((slope*i + intercept) % modulus < threshold
                                           for i in range(count))
                        assert count_below(count, modulus, slope, intercept,
                                           threshold) == direct_count
                        count_cases += 1
    for n in range(1, 25):
        for d in range(n):
            for lo in range(n):
                for hi in range(lo + 1, n + 1):
                    bands, _ = check_case(n, d, lo, hi, full_words=True)
                    max_bands = max(max_bands, bands)
                    cases += 1
                    entry_cases += n
    random_source = random.Random(20261202)
    for _ in range(500):
        n = random_source.randint(1, 512)
        d = random_source.randrange(n)
        lo = random_source.randrange(n)
        hi = random_source.randint(lo + 1, n)
        bands, _ = check_case(n, d, lo, hi, full_words=True)
        max_bands = max(max_bands, bands)
    huge = []
    specs = [(2**bits, 1, 0, 1) for bits in (20, 40, 60)]
    specs += [(2**60, 2**40, 0, 2**19),
              (2**60, 2**40 + 1, 0, 2**59 + 31),
              (2**60, 2**40 + 1, 123456789, 123456789 + 2**39)]
    fib_a, fib_b = 1, 1
    while fib_b < 2**59:
        fib_a, fib_b = fib_b, fib_a + fib_b
    specs += [(fib_b, fib_a, 0, 1), (fib_b, fib_a, 71, 71 + fib_b // 7)]
    for n, d, lo, hi in specs:
        work = Work()
        p = construct(n, d, lo, hi, b"ab", work)
        certify(p)
        if hi-lo == 1:
            assert p.bands == (type(p.bands[0])(lo, hi, 0, n // gcd(n, d)),)
        if d == 1:
            assert work.euclid_rounds < 1000
        huge.append({"n": n, "d": d, "lo": lo, "hi": hi,
                     "bands": [asdict(b) for b in p.bands], "work": asdict(work)})
    invalid = [(0, 0, 0, 1, b"x"), (4, 4, 0, 1, b"x"),
               (4, -1, 0, 1, b"x"), (4, 1, 2, 2, b"x"),
               (4, 1, 0, 5, b"x"), (4, 1, -1, 2, b"x"),
               (True, 0, 0, 1, b"x"), (4, 1, 0, 2, "x")]
    for args in invalid:
        try:
            construct(*args)
        except ValueError:
            pass
        else:
            raise AssertionError("accepted malformed contract")
    print(json.dumps({"floor_sum_cases": floor_cases, "modular_count_cases": count_cases,
                      "exhaustive_rotations_intervals": cases,
                      "exhaustive_marked_rows": entry_cases, "seeded_cases": 500,
                      "max_bands": max_bands, "invalid_cases": len(invalid),
                      "huge": huge, "failures": 0}, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
