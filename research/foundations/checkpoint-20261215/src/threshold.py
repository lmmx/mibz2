"""Nonlinear readouts that forget source layers, exhaustive exact GF(2) calculation."""

import itertools
from contacts import butterfly, dimension


def subsets(n, k):
    return itertools.combinations(range(n), k)


def verify(h):
    m = 1 << h
    s = h * (m // 2)
    full = 1 << s
    assert s <= 12
    one = (1 << full) - 1
    y = [butterfly(h, t) for t in range(full)]
    bits = [
        sum(((w[a] >> d) & 1) << t for t, w in enumerate(y))
        for d in range(h)
        for a in range(m)
    ]
    # Product basis up to r, including 1. Test all coefficient combinations
    # implicitly by quotienting by the differences within the same layer view.
    prod = [one]
    delta = ((1 << (m // 2)) - 1) << ((h - 1) * (m // 2))
    for r in range(1, h + 1):
        for c in subsets(m * h, r):
            v = one
            for i in c:
                v &= bits[i]
            prod.append(v)
        for k in range(1, h + 1):
            combined = {}
            can_see = False
            for view in subsets(h, k):
                keep = sum(1 << (d * m // 2 + i) for d in view for i in range(m // 2))
                index = [t & keep for t in range(full)]
                # Smallest representative of each view. Eliminate viewed
                # differences and retain a basis of all invariant polynomials.
                pivot = {}
                for v in prod:
                    diff = v ^ sum(((v >> j) & 1) << t for t, j in enumerate(index))
                    while diff:
                        i = diff.bit_length()
                        if i not in pivot:
                            pivot[i] = diff, v
                            break
                        f, g = pivot[i]
                        diff ^= f
                        v ^= g
                    if diff == 0 and v:
                        if (v ^ (v >> delta)) & 1:
                            can_see = True
                        while v:
                            i = v.bit_length()
                            if i not in combined:
                                combined[i] = v
                                break
                            v ^= combined[i]
            # Number of distinct answers identifiable by arbitrary postprocessing.
            basis = list(combined.values())
            assert dimension(basis) == len(basis)
            classes = len(
                {
                    sum(((x >> t) & 1) << i for i, x in enumerate(basis))
                    for t in range(full)
                }
            )
            assert (classes == full) == (r + k >= h + 1) == can_see
            print(h, r, k, len(basis) - 1, classes, full, int(can_see))


def prove_by_construction(h, seed, tries):
    from random import Random

    rng = Random(seed)
    m = 1 << h
    for _ in range(tries):
        t = rng.getrandbits(h * m // 2)
        y = butterfly(h, t)
        for k in range(1, h + 1):
            a = list(range(m))
            for d in range(h):
                s = max(d + 1 - k, 0)
                mask = (1 << s) - 1
                # Form all window observations without access to output.
                choice = list(range(m))
                for j in range(s, d + 1):
                    for i, lane in enumerate(choice):
                        cap = (lane & ((1 << j) - 1)) | ((lane >> (j + 1)) << j)
                        choice[i] ^= ((t >> (j * (m // 2) + cap)) & 1) << j
                e = [(x >> d) & 1 for x in choice]
                # Same observations as degree s+1 polynomials on output.
                f = [0] * m
                for i, z in enumerate(y):
                    f[(i & ~mask) | (z & mask)] ^= (z >> d) & 1
                assert e == f
                for i, z in enumerate(a):
                    v = e[(i & ~mask) | (z & mask)]
                    a[i] = (z & ~(1 << d)) | (v << d)
            assert a == y
    print("window construction checked", h, seed, tries)


if __name__ == "__main__":
    print("h r k rank_without_constant classes total sees_global_flip")
    for h in [1, 2, 3]:
        verify(h)
    for h in [4, 7, 11]:
        prove_by_construction(h, 20261215, 6)
