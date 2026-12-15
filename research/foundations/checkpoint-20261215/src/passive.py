"""Test a decoder with no forward half-matching, using dead addresses once."""

from collections import Counter
from itertools import permutations, product

from gaps import encode


def run(n, b, ws, freq):
    a, b = list(range(1, n + 1)), list(b)
    x, y, h, _, s, t = encode(a, b, n)
    # Never construct a forward partner array.
    J = [i - 1 for i in range(n + 1)]
    P = [0] * (n + 1)
    for i, j in zip([0] + b, b):
        P[j] = h if i == x else i + 1
    assert P[1:] == t[1:]
    del s, t
    paid = set()
    made = set()
    widths = [0] + list(ws)
    peak = 0

    def follow(i, pay):
        u = P[i]
        old = []
        while J[u] < 0:
            assert u not in old
            old.append(u)
            if pay:
                assert u not in paid
                paid.add(u)
            u = -J[u]
        if pay:
            freq["hops", len(old)] += 1
        return u, old

    while a:
        l, r = widths[x], widths[y]
        assert min(l, r) > 0
        J[h] = x if l < r else y
        if l < r:
            a.pop()
            a.insert(a.index(y) + 1, x)
            widths[y] -= l
            h, x = x, J[x]
        else:
            v, chain = follow(y, True)
            peak = max(peak, len(chain))
            if l > r:
                b.pop()
                b.insert(b.index(x) + 1, y)
                widths[x] -= r
                if chain:
                    P[y] = v
                h, y = v, J[v]
            else:
                a.pop()
                b.pop()
                p, q = J[x], J[v]
                if x != y:
                    b[b.index(x)] = y
                    P[y] = P[x]
                if x != v:
                    J[x] = -v
                    made.add(x)
                h, x, y = (v if x != v else 0), p, q
        x1, y1, h1, R, _, T = encode(a, b, n)
        assert (x, y, h) == (x1, y1, h1)
        pending = set()
        for i in a:
            v, alias = follow(i, False)
            assert T[i] == v and (i == h or J[i] == R[i])
            assert not pending.intersection(alias)
            pending.update(alias)
        assert paid.isdisjoint(pending)
        assert made == paid | pending
    assert paid == made
    return peak


if __name__ == "__main__":
    stats = Counter()
    for n in range(1, 7):
        largest = (-1,)
        for b in permutations(range(1, n + 1)):
            for w in product(range(1, 4 if n <= 5 else 3), repeat=n):
                peak = run(n, b, w, stats)
                if peak > largest[0]:
                    largest = peak, b, w
        print(n, largest)
    print(sorted(stats.items()))
