"""Exhaustive incidence/degree calculations. No external dependencies."""

import itertools
import math


def dimension(rows):
    piv = {}
    for x in rows:
        while x:
            i = x.bit_length()
            if i not in piv:
                piv[i] = x
                break
            x ^= piv[i]
    return len(piv)


def butterfly(h, controls):
    m = 1 << h
    y = list(range(m))
    for d in range(h):
        for i, p in enumerate(y):
            a = (p & ((1 << d) - 1)) | ((p >> (d + 1)) << d)
            y[i] ^= ((controls >> (d * (m // 2) + a)) & 1) << d
    return y


def check(h):
    m = 1 << h
    s = h * (m // 2)
    full = 1 << s
    assert s <= 12
    Y = [butterfly(h, t) for t in range(full)]
    assert len(set(map(tuple, Y))) == full
    assert all(sorted(y) == list(range(m)) for y in Y)
    # Rows are bitsets indexed by all switch settings. Coordinates y_d(a).
    nr = full // 8 + 1

    def bits(fn):
        w = bytearray(nr)
        for u, y in enumerate(Y):
            if fn(u, y):
                w[u // 8] |= 1 << (u % 8)
        return int.from_bytes(w, "little")

    one = (1 << full) - 1
    obs = [[bits(lambda u, y: (y[a] >> d) & 1) for a in range(m)] for d in range(h)]
    sw = [bits(lambda u, y: (u >> i) & 1) for i in range(s)]
    columns = list(itertools.chain(*obs))
    rank = dimension(columns + [one]) - 1
    assert rank == (h - 1) * m + 1
    products = [one]
    for k in range(1, h + 1):
        near = 0
        for d in range(h):
            # Functions of the first d+1 layers. Impose zero difference when
            # each early switch varies. Rank after quotient by constants.
            erase = max(0, d + 1 - k)
            before = erase * (m // 2)
            # Truncate each difference to samples whose switch bit is zero
            # (shifting otherwise crosses from a different switch assignment).
            shifted = [
                sum(
                    ((w ^ (w >> (1 << j))) & (one ^ sw[j])) << (full * j)
                    for j in range(before)
                )
                for w in obs[d]
            ]
            near += dimension(obs[d] + [one]) - 1 - dimension(shifted)
        assert near == k * m - (1 << k) + 1
        # Intersection of all degree <= k output functions with the entire
        # linear span of the source switches, modulo constants.
        for indices in itertools.combinations(range(h * m), k):
            w = one
            for j in indices:
                w &= columns[j]
            products.append(w)
        angular = dimension(products) + s - dimension(products + sw)
        assert angular == sum(
            (1 << (h - d - 1)) * sum(math.comb(d, i) for i in range(k))
            for d in range(h)
        )
        print(
            "h",
            h,
            "k",
            k,
            "switches",
            s,
            "output linear",
            rank,
            "last k",
            near,
            "input linear from degree k",
            angular,
        )
    # Direct recovery from mixed marginals, all settings, without reading a switch.
    for t, y in enumerate(Y):
        answer = 0
        for d in range(h):
            for tail in range(1 << (h - d - 1)):
                lo = tail << (d + 1)
                table = [0] * (1 << d)
                for j in range(1 << d):
                    v = y[lo + j]
                    table[v % len(table)] ^= (v >> d) & 1
                for i, b in enumerate(table):
                    answer |= b << (d * m // 2 + (tail << d) + i)
        assert answer == t


def dimensions(h):
    m = 1 << h
    print("table h", h, "switches", h * m // 2, "all output linear", (h - 1) * m + 1)
    for k in range(1, h + 1):
        a = sum(
            (1 << (h - d - 1)) * sum(math.comb(d, i) for i in range(k))
            for d in range(h)
        )
        print(k, k * m - (1 << k) + 1, a)


if __name__ == "__main__":
    for h in (1, 2, 3):
        check(h)
    dimensions(11)
