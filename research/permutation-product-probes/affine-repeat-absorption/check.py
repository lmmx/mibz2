#!/usr/bin/env python3
"""Exact reference: one shared word, affine counts, constant/translation maps."""

from bisect import bisect_right
from dataclasses import dataclass
from itertools import permutations, product
import json
import random


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    a: int
    b: int
    c: int
    d: int
    e: int
    h: int

    def at(self, x):
        return self.a * x + self.b, self.c * x + self.d, self.e * x + self.h

    def coefficients(self):
        return self.a, self.b, self.c, self.d, self.e, self.h


def validate(bands, n):
    if type(n) is not int or n < 1 or not bands:
        raise ValueError("positive domain and nonempty cover required")
    end = 0
    for q in bands:
        fields = (q.lo, q.hi) + q.coefficients()
        if any(type(v) is not int for v in fields):
            raise ValueError("integer coefficients required")
        if q.lo != end or not q.lo < q.hi <= n or q.a not in (0, 1):
            raise ValueError("invalid cover or map slope")
        for x in (q.lo, q.hi - 1):
            y, reps, steps = q.at(x)
            if not 0 <= y < n or reps < 0 or steps < 0:
                raise ValueError("image/count outside contract")
        end = q.hi
    if end != n:
        raise ValueError("incomplete cover")


def coalesce(bands):
    out = []
    for q in bands:
        if out and out[-1].hi == q.lo and out[-1].coefficients() == q.coefficients():
            old = out.pop()
            out.append(Band(old.lo, q.hi, *q.coefficients()))
        else:
            out.append(q)
    return out


def compose(f, g, n):
    """Do f then g; no row expansion. Returns canonical equal-coefficient runs."""
    validate(f, n)
    validate(g, n)
    starts = [q.lo for q in g]
    out = []
    for q in f:
        x = q.lo
        j = bisect_right(starts, q.a * x + q.b) - 1
        while x < q.hi:
            r = g[j]
            end = q.hi if q.a == 0 else min(q.hi, r.hi - q.b)
            out.append(Band(
                x, end, r.a * q.a, r.a * q.b + r.b,
                q.c + r.c * q.a, q.d + r.c * q.b + r.d,
                q.e + r.e * q.a, q.h + r.e * q.b + r.h,
            ))
            x = end
            j += 1
    raw = len(out)
    out = coalesce(out)
    validate(out, n)
    return out, raw


def evaluate(bands, n, x, word=b"ab"):
    if not isinstance(word, bytes) or not word or not 0 <= x < n:
        raise ValueError("nonempty byte word and valid row required")
    q = bands[bisect_right([r.lo for r in bands], x) - 1]
    y, reps, steps = q.at(x)
    return y, word * reps, steps


def power(bands, n, exponent):
    if type(exponent) is not int or exponent < 0:
        raise ValueError("nonnegative integer power required")
    validate(bands, n)
    out = [Band(0, n, 1, 0, 0, 0, 0, 0)]
    base = bands
    stats = {"compositions": 0, "max_bands": max(len(base), 1), "max_raw": 0}
    while exponent:
        if exponent & 1:
            out, raw = compose(out, base, n)
            stats["compositions"] += 1
            stats["max_raw"] = max(stats["max_raw"], raw)
            stats["max_bands"] = max(stats["max_bands"], len(out))
        exponent >>= 1
        if exponent:
            base, raw = compose(base, base, n)
            stats["compositions"] += 1
            stats["max_raw"] = max(stats["max_raw"], raw)
            stats["max_bands"] = max(stats["max_bands"], len(base))
    return out, stats


def rotation_absorber(n):
    out = [Band(0, 1, 0, 0, 0, 0, 0, 0)]
    if n > 2:
        out.append(Band(1, n - 1, 1, 1, 0, 1, 0, 1))
    if n > 1:
        out.append(Band(n - 1, n, 0, 0, -1, n, -1, n))
    return out


def dense_map(p, counts, anchors=()):
    return coalesce([
        Band(x, x + 1, 0, x if x in anchors else y, 0,
             0 if x in anchors else counts[x], 0, 0 if x in anchors else 1)
        for x, y in enumerate(p)
    ])


def expected_raw(f, g):
    return len(f) + sum(
        q.a == 1 and q.lo + q.b < r.lo < q.hi + q.b
        for q in f for r in g[1:]
    )


def check_pair(f, g, n, word=b"ab"):
    out, raw = compose(f, g, n)
    assert raw == expected_raw(f, g)
    for x in range(n):
        y, left, steps = evaluate(f, n, x, word)
        z, right, more = evaluate(g, n, y, word)
        assert evaluate(out, n, x, word) == (z, left + right, steps + more)
    return out


def random_map(rng, n):
    out = []
    lo = 0
    while lo < n:
        hi = rng.randrange(lo + 1, n + 1)
        a = rng.randrange(2)
        b = rng.randrange(-lo, n - hi + 1) if a else rng.randrange(n)
        c, e = rng.randrange(-3, 4), rng.randrange(-3, 4)
        d = rng.randrange(4) - min(c * lo, c * (hi - 1))
        h = rng.randrange(4) - min(e * lo, e * (hi - 1))
        out.append(Band(lo, hi, a, b, c, d, e, h))
        lo = hi
    return out


def main():
    result = {"total_map_pairs": 0, "random_pairs": 0,
              "associativity_rows": 0, "permutation_anchor_cases": 0,
              "stopped_rows": 0, "first_returns": 0, "rotation_rows": 0,
              "counterfamily_sizes": 0, "malformed_rejected": 0}
    for n in range(1, 4):
        for p in product(range(n), repeat=n):
            for q in product(range(n), repeat=n):
                for counts in ([0] * n, [1] * n, list(range(n))):
                    check_pair(dense_map(p, counts), dense_map(q, counts), n)
                    result["total_map_pairs"] += 1
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randrange(1, 129)
        f, g, h = (random_map(rng, n) for _ in range(3))
        fg = check_pair(f, g, n)
        gh = check_pair(g, h, n)
        lhs = check_pair(fg, h, n)
        rhs = check_pair(f, gh, n)
        result["random_pairs"] += 4
        for x in range(n):
            assert evaluate(lhs, n, x) == evaluate(rhs, n, x)
            result["associativity_rows"] += 1
    for n in range(1, 6):
        for p in permutations(range(n)):
            for mask in range(1, 1 << n):
                anchors = {x for x in range(n) if mask >> x & 1}
                counts = [x % 3 for x in range(n)]
                base = dense_map(p, counts)
                stopped = dense_map(p, counts, anchors)
                powered, _ = power(stopped, n, n)
                returned = check_pair(base, powered, n)
                result["permutation_anchor_cases"] += 1
                for x in range(n):
                    y, reps, steps = x, 0, 0
                    for _ in range(n):
                        if y in anchors:
                            break
                        reps += counts[y]
                        y = p[y]
                        steps += 1
                    assert evaluate(powered, n, x) == (y, b"ab" * reps, steps)
                    result["stopped_rows"] += 1
                    if x in anchors:
                        y, reps, steps = p[x], counts[x], 1
                        while y not in anchors:
                            reps += counts[y]
                            y = p[y]
                            steps += 1
                        assert evaluate(returned, n, x) == (y, b"ab" * reps, steps)
                        result["first_returns"] += 1
    for n in range(1, 129):
        for k in (0, 1, n // 2, n - 1, n, n + 7):
            got, stats = power(rotation_absorber(n), n, k)
            assert stats["max_bands"] <= 3
            for x in range(n):
                distance = n - x if x else 0
                steps = min(k, distance)
                assert evaluate(got, n, x) == ((x + steps) % n, b"ab" * steps, steps)
                result["rotation_rows"] += 1
    n = 10**12
    huge, stats = power(rotation_absorber(n), n, n)
    assert len(huge) == 2 and stats["max_bands"] <= 3
    for x in (0, 1, n // 2, n - 1):
        q = huge[0 if x == 0 else 1]
        assert q.at(x) == (0, n - x if x else 0, n - x if x else 0)
    result["trillion_row"] = {**stats, "final_bands": len(huge), "n": n}
    for n in range(4, 129):
        low, high, distances = 1, n - 1, [0]
        while low <= high:
            distances.append(low)
            low += 1
            if low <= high:
                distances.append(high)
                high -= 1
        assert sorted(distances) == list(range(n))
        assert all(a + c != 2 * b for a, b, c in zip(distances, distances[1:], distances[2:]))
        row_at = {d: x for x, d in enumerate(distances)}
        p = [row_at[(d - 1) % n] for d in distances]
        stopped, _ = power(dense_map(p, [1] * n, {0}), n, n)
        for x, d in enumerate(distances):
            assert evaluate(stopped, n, x, b"z") == (0, b"z" * d, d)
        result["counterfamily_sizes"] += 1
    good = Band(0, 2, 1, 0, 0, 0, 0, 0)
    malformed = [([], 2), ([good], 0), ([good], True),
                 ([Band(1, 2, 0, 0, 0, 0, 0, 0)], 2),
                 ([good, good], 2), ([good], 3),
                 ([Band(0, 2, 2, 0, 0, 0, 0, 0)], 2),
                 ([Band(0, 2, 0, -1, 0, 0, 0, 0)], 2),
                 ([Band(0, 2, 1, 1, 0, 0, 0, 0)], 2),
                 ([Band(0, 2, 0, 0, -1, 0, 0, 0)], 2),
                 ([Band(0, 2, 0, 0, 0, 0, -1, 0)], 2),
                 ([Band(0, 2, True, 0, 0, 0, 0, 0)], 2)]
    for bands, size in malformed:
        try:
            validate(bands, size)
        except ValueError:
            result["malformed_rejected"] += 1
        else:
            raise AssertionError("accepted malformed input")
    assert b"a" + b"b" != b"b" + b"a"
    result["failures"] = 0
    print(json.dumps(result, indent=2, sort_keys=True))


if __name__ == "__main__":
    main()
