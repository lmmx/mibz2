"""Finite audits of disjointness, side information and the scatter codebook."""

from itertools import combinations, product
from collections import defaultdict
from math import comb, isqrt, log2
from random import Random

gen = Random(7381113)


def compositions(b, k):
    if k == 1:
        yield (b,)
    else:
        for i in range(1, b - k + 2):
            for a in compositions(b - i, k - 1):
                yield (i,) + a


def triple(x, y, z):
    m = isqrt(x + y + z) + 1
    return (z + y // m) % m, (x % m + y % m + z % m) // m


def start(i, n, u, c, d):
    m = isqrt(d) + 1
    if i == 0:
        return (-(n // m) * m) % d
    if i == 1:
        z = (u - n // m) % m
        return (d - n % m - z) % m
    y = (u - n % m) % m
    a = d // m - c - n // m - y
    return (-a * m - n) % d


def test_wrap():
    count = wrap = tot = 0
    for d in range(3, 156):
        book = defaultdict(set)
        for a, b, c in compositions(d, 3):
            h = triple(a, b, c)
            book[h].add((a, b, c))
            L = [start(i, n, *h, d) for i, n in enumerate((a, b, c))]
            assert all(0 <= x < d for x in L)
            assert [(x + n) % d for x, n in zip(L, (a, b, c))] == L[1:] + L[:1]
            assert L[1] + b <= d and L[2] + c <= d
            wrap += L[0] + a > d
            count += 1
        assert len(book) <= 3 * (isqrt(d) + 1)
        tot += len(book)
    for _ in range(45000):
        d = gen.randrange(3, 2**55)
        j, k = sorted(gen.sample(range(1, d), 2))
        u, c = triple(j, k - j, d - k)
        L = [start(i, n, u, c, d) for i, n in enumerate((j, k - j, d - k))]
        assert (
            (L[0] + j) % d == L[1]
            and L[1] + k - j == L[2]
            and (L[2] + d - k) % d == L[0]
        )
    print("triples", count, "wraps", wrap, "messages", tot, "large", 45000)


def pair_layout(x, b, s, step):
    k = len(x)
    r = (k + step - 1) // step
    g = s // max(1, r - 1) + 1
    groups = [sum(x[t : t + step]) for t in range(0, k, step)]
    advice = tuple((z + g - 1) // g for z in groups[:-1])
    sizes = [g * z for z in advice]
    sizes.append(b + s - sum(sizes))
    assert all(0 < m <= n for m, n in zip(groups, sizes))
    cells = set()
    pos = 0
    for i, t in enumerate(sizes):
        for j in range(step):
            q = i * step + j
            if q >= len(x):
                break
            for v in range(x[q]):
                z = pos + t - 1 - v if j else pos + v
                assert 0 <= z < b + s and z not in cells
                cells.add(z)
        pos += t
    assert len(cells) == b
    return advice


def test_pair():
    count = 0
    for k in range(2, 8):
        for b in range(k, 17):
            for s in {0, 1, 4, b}:
                for step in (1, 2):
                    seen = defaultdict(int)
                    for x in compositions(b, k):
                        seen[pair_layout(x, b, s, step)] += 1
                        count += 1
                    m = k // 2
                    bound = 2 * sum(
                        comb(k, h) * comb(b - k, h) * comb(s + k - h - 1, k - h - 1)
                        for h in range(m + 1)
                    )
                    assert max(seen.values()) <= bound
                    if step == 1:
                        assert max(seen.values()) <= comb(s + k - 1, k - 1)
                    if s == 0:
                        r = (k + step - 1) // step
                        assert len(seen) == comb(b - k + r - 1, r - 1)
    print("interval layouts", count)


def balanced(u, r):
    if r == 1:
        yield (tuple(u),)
        return
    for s in combinations(u, len(u) // r):
        for z in balanced(tuple(e for e in u if e not in s), r - 1):
            yield (s,) + z


def experiment(r, d):
    # Audit distinct subset names, disjoint claims, and the entropy inequality.
    j = comb(d, d // r)
    sets = list(combinations(range(d), d // r))
    best = (0, None)
    considered = ok = 0
    for _ in range(5):
        w = [gen.randrange(1, 2 * r * j + 1) for _ in range(d)]
        index = defaultdict(list)
        for a in sets:
            index[sum(w[t] for t in a)].append(a)
        if sum(len(v) == 1 for v in index.values()) > best[0]:
            best = (sum(len(v) == 1 for v in index.values()), (w, index))
    w, index = best[1]
    families = set()
    for layout in balanced(tuple(range(d)), r):
        considered += 1
        x = tuple(sum(w[t] for t in a) for a in layout)
        if any(len(index[a]) != 1 for a in x):
            continue
        assert tuple(index[a][0] for a in x) == layout
        assert sum(x) == sum(w)
        families.add(x)
        ok += 1
    assert ok == len(families) and 2 * ok >= considered
    print("balanced", r, d, "total", sum(w), "unique", ok, "of", considered)
    return ok


def entropy(x):
    return -sum(p * log2(p) for p in x if p > 0)


def test_entropy():
    n = 0
    for k in range(2, 12):
        z = entropy([1 / k, 1 - 1 / k])
        for _ in range(5000):
            a = [gen.expovariate(1) ** 3 for _ in range(k)]
            p = [x / sum(a) for x in a]
            assert sum(entropy([q, 1 - q]) for q in p) + 1e-11 >= entropy(
                p
            ) * k * z / log2(k)
            n += 1
    print("entropy distributions", n)


# Exercise every stratum and every mixed-radix shift with small powers of two.
# For these tiny radices use the one-piece family when q >= 2.
def test_radix():
    count = alloc = 0
    for k in range(2, 6):
        for x in compositions(35, k):
            if tuple(sorted(x)) != x:
                continue
            low = [1] + [1 << (v.bit_length() - 1) for v in x[:-1]]
            q = [b // a for a, b in zip(low, low[1:])]
            seen = set()
            for who in product(
                *[list(range(j, k)) if v > 1 else [-1] for j, v in enumerate(q)]
            ):
                z = [0] * k
                for j, i in enumerate(who):
                    if i >= 0:
                        z[i] += low[j]
                b = tuple(a - w for a, w in zip(x, z))
                assert min(b) >= 1 and b not in seen
                seen.add(b)
                for i in range(k):
                    u = x[i] - b[i]
                    for j, d in enumerate(q):
                        assert (u // low[j]) % d == int(who[j] == i)
                alloc += 1
            count += 1
    print("sorted sizes", count, "valid translates", alloc)


if __name__ == "__main__":
    test_pair()
    test_wrap()
    test_radix()
    test_entropy()
    for a in [(3, 6), (3, 9), (3, 12), (4, 8), (5, 10)]:
        experiment(*a)
