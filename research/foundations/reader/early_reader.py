"""Exact integer bounds for early common advice with late block choices."""

from pathlib import Path
import csv, sys, math


def coeff(costs):
    v = [1]
    for c in costs:
        v += [0] * c
        for i in range(len(v) - 1, c - 1, -1):
            v[i] += v[i - c]
    return v


def size(k):
    assert k >= 1
    return (k - 1).bit_length()


def bounds(costs, budgets):
    k = len(costs)
    n = 2**k
    w = sum(costs)
    stop = sum((c + 1) // 2 for c in costs)
    v = coeff(costs)
    assert v == v[::-1] and sum(v) == n
    balls = []
    first = []
    p = q = 0
    for i, a in enumerate(v):
        balls.append(p)
        first.append(q)
        p += a
        q += i * a
    for j in budgets:
        assert j >= 0
        if j >= stop:
            yield j, 0, 0, 0, 0, 0
            continue
        b = balls[j + 1]
        # bound a single class by a convex majorant at each possible height
        u, L = min(
            [(n, 0)]
            + [((l * balls[l] - first[l]) // (l - j), l) for l in range(j + 1, w + 1)]
        )
        assert b <= u <= n
        # integers only. ceil(n ln(b)/b) + floor(n/b) suffices. ln(b)<=ceil(log2 b)*.694
        num = 694 * size(b)
        up = min(n, (n * num + 1000 * b - 1) // (1000 * b) + n // b)
        # symmetric endpoints use complementary choices
        if 2 * j >= w:
            up = min(up, 2)
        # exact by fixed caps, no more than one bit per block over individual allowances
        rem = stop - j
        reveal = 0
        for a in sorted(((c + 1) // 2 for c in costs), reverse=True):
            if rem <= 0:
                break
            reveal += 1
            rem -= a
        up = min(up, 1 << reveal)
        lo = max(2, (n + u - 1) // u)
        assert lo <= up
        yield j, size(lo), size(up), reveal, L, (math.log2(n) - math.log2(b))


def pilot(t):
    """One majority, after possibly revealing specified coordinates."""
    tx = sum(u % 2 for u in t)
    w = 3 * sum(t)
    best = (w + tx) // 2
    for gap in range(1, max(t, default=0) + 1, 2):
        use = sum(u % 2 for u in t if u >= gap)
        if use:
            use -= (use + 1) % 2
            best = min(best, (w + tx - use - 3 * gap) // 2)
    return best


def check():
    # compare all configurations to the direct count
    from itertools import product

    for weights in [
        [2, 5, 3],
        [3] * 5,
        [5, 4, 3, 1],
        [6, 2, 4, 3],
        [1] * 6,
        [2, 1],
        [2, 3, 4, 5, 6],
    ]:
        n = 1 << len(weights)
        d = list(bounds(weights, range(1 + sum(weights))))
        for shifts in product(*(range(1 + x // 2) for x in weights)):
            p = [0]
            for a, w in zip(shifts, weights):
                p = [x + a for x in p] + [x + w - a for x in p]
            for j, lo, _, _, l, _ in d:
                count = sum(x <= j for x in p)
                if count:
                    assert size((n + count - 1) // count) >= lo
                if l:
                    v = coeff(weights)
                    assert count * (l - j) <= sum(
                        max(0, l - i) * x for i, x in enumerate(v)
                    )


if __name__ == "__main__":
    check()
    costs = [int(r["d"]) for r in csv.DictReader(Path(sys.argv[1]).open())]
    cap = sum((x + 1) // 2 for x in costs)
    assert len(costs) == 233 and cap == 5979
    from two_layouts import solve

    t = sorted((x // 3 for x in costs), reverse=True)
    bound = solve(t, max(t))[0][0]
    one = pilot(t)
    assert (sum(costs) - bound + 1) // 2 == one == 5902
    mixed = [r + 1 for r in range(len(t) + 1)]
    pilot_caps = [pilot(t[r:]) for r in range(len(t) + 1)]
    print("breaks,reads,lower_bits,upper_bits,fixed_bits,l,ball_bits")
    for j, a, b, r, l, h in bounds(
        costs,
        [
            0,
            27,
            100,
            500,
            1000,
            2000,
            3000,
            4000,
            4500,
            5000,
            5250,
            5500,
            5650,
            5750,
            5800,
            5900,
            5901,
            5902,
            5916,
            5917,
            5918,
            5978,
            5979,
        ],
    ):
        b = min(b, min(x for x, y in zip(mixed, pilot_caps) if y <= j))
        if j < one:
            a = max(a, 2)
        assert a <= b
        print(j, j + len(costs), a, b, r, l, f"{h:.6f}", sep=",")
