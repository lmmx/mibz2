"""Intersection with sum of source cylinders, including cancellations."""

from itertools import combinations
from contacts import butterfly


def verify(h):
    m = 1 << h
    n = h * m // 2
    full = 1 << n
    one = (1 << full) - 1
    y = [butterfly(h, t) for t in range(full)]
    bits = [
        sum(((w[a] >> d) & 1) << t for t, w in enumerate(y))
        for d in range(h)
        for a in range(m)
    ]
    low = [sum((1 - (t >> j & 1)) << t for t in range(full)) for j in range(n)]

    def coeff(v):
        for j in range(n):
            v ^= (v & low[j]) << (1 << j)
        return v

    def degree(t):
        return sum(bool((t >> (j * m // 2)) & ((1 << (m // 2)) - 1)) for j in range(h))

    high = [sum(int(degree(t) > k) << t for t in range(full)) for k in range(h + 1)]
    a = sum((i.bit_count() & 1) << (n - m // 2 + i) for i in range(m // 2))
    b = a ^ (((1 << (m // 2)) - 1) << (n - m // 2))
    assert y[a] != y[b]
    prod = [(one, 1)]
    for r in range(1, h + 1):
        for js in combinations(range(m * h), r):
            w = one
            for j in js:
                w &= bits[j]
            prod.append((w, coeff(w)))
        for k in range(1, h + 1):
            pivot = {}
            basis = {}
            for v, z in prod:
                d = z & high[k]
                while d:
                    i = d.bit_length()
                    if i not in pivot:
                        pivot[i] = d, v
                        break
                    e, w = pivot[i]
                    d ^= e
                    v ^= w
                if not d:
                    while v:
                        i = v.bit_length()
                        if i not in basis:
                            basis[i] = v
                            break
                        v ^= basis[i]
            can_see = any((x >> a ^ x >> b) & 1 for x in basis.values())
            assert can_see == (r + k >= h + 1)
            p = list(basis.values())
            classes = len(
                {sum(((x >> t) & 1) << i for i, x in enumerate(p)) for t in range(full)}
            )
            assert (classes == full) == can_see
            print(h, r, k, len(p) - 1, classes, full, int(can_see))


if __name__ == "__main__":
    print("h r k rank_without_constant classes total sees_parity_vs_complement")
    for h in [1, 2, 3]:
        verify(h)
