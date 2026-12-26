"""Exhaust all small output orders, cuts, maps and pairs of independent charts."""

from itertools import permutations

from verify_theorems import build_first_return, compose_power


def relation(p, mask):
    """Encode the uncut directed neighbours as a bit set."""
    n = len(p)
    return sum(1 << (x * n + y) for i, (x, y) in enumerate(zip(p, p[1:])) if mask >> i & 1)


def check(n):
    """Verify both chart inequalities and attainability at every queue count."""
    # Simultaneous relabeling by f^-1 makes X natural. For n<=4
    # additionally repeat without normalizing, with every f and g.
    natural = tuple(range(n))
    maps = list(permutations(natural))
    covers = {relation(p, mask) for p in maps for mask in range(1 << (n - 1))}
    occ = int.bit_count
    tests = bridges = 0
    for f in maps if n <= 4 else [natural]:
        x = relation(f, -1)
        for g in maps:
            y = relation(tuple(f[i] for i in g), -1)
            d = n - occ(x & y)
            assert d == 1 + sum(b != a + 1 for a, b in zip(g, g[1:]))
            opt = [2 * n + 1] * (n + 1)
            for q in covers:
                b = n - occ(q)
                p = n - occ(x & q)
                r = n - occ(y & q)
                assert p + r == d + b + occ((x & y) & ~q) + occ(q & ~(x | y))
                assert d + p - 1 == r + occ(x & ~(y | q)) + occ((y & q) & ~x)
                assert p + r >= b + max(b, d)
                opt[b] = min(opt[b], p + r)
                tests += 1
                if n <= 4:
                    for z in covers:
                        fee = n - occ(q & z)
                        assert p + fee + n - occ(y & z) >= d + b + n - occ(z)
                        bridges += 1
            for b in range(1, n + 1):
                assert opt[b] == b + max(b, d)
    print(n, len(covers), tests, bridges)
    return tests, bridges


def witnesses():
    """Exhibit different splits, separate charts and forced byte membership."""
    col = (1, 0, 0, 0, 0)
    s = (0, 1, 3, 4)
    p, w, *_ = build_first_return(col, s)
    pp, ww = compose_power(p, w, 2)
    assert pp == [2, 3, 0, 1] and ww[0] == ww[1] == (0, 0, 0)
    assert [len(w[i]) for i in [0, p[0], 1, p[1]]] == [1, 2, 2, 1]
    print("unequal splits", col, s, p, w, pp, ww)
    # Distinct letters let stable sort generate any permutation.
    # One source order, two common-chart programs versus two free charts.
    col = (3, 2, 0, 1)
    p, _, *_ = build_first_return(col, range(4))
    assert p == [2, 3, 1, 0]
    x = relation(p, -1)
    y = relation([p[i] for i in p], -1)
    d = 4 - (x & y).bit_count()
    assert d == 3 and x != y
    assert (4 - (x & x).bit_count(), 4 - (y & y).bit_count()) == (1, 1)
    print("separate charts", col, p, d, "common total", 1 + d, "separate", 2, "bridge", d)
    # All output labels differ. Even an optimal fixed-membership order
    # has four queues. A purported one-queue square bound fails.
    assert 4 - (y & y).bit_count() == 1 < d
    # A fixed membership counterexample to attaining the free-order minimum.
    # Choose a color cut that severs an adjacency shared by both maps.
    p, _, _, l, *_ = build_first_return((0, 1, 0, 1), range(4))
    assert list(l) == [0, 1, 0, 1]
    for col in [(0, 1, 0, 1), (1, 0, 1, 0), (1, 0, 0, 1), (0, 1, 0, 0), (1, 1, 0, 0)]:
        p, _, _, l, *_ = build_first_return(col, range(4))
        x = relation(p, -1)
        y = relation([p[i] for i in p], -1)
        q = [
            sum(1 << (i * 4 + j) for i, j in zip(a, a[1:]) if l[i] == l[j])
            for a in permutations(range(4))
        ]
        d = 4 - (x & y).bit_count()
        b = len(set(l))
        cost = min(8 - (x & z).bit_count() - (y & z).bit_count() for z in q)
        if cost > b + max(b, d):
            print("fixed buckets", col, p, b, d, cost)
            break
    else:
        raise AssertionError("missing strict example")


if __name__ == "__main__":
    witnesses()
    print("n covers common separate")
    checks = [check(n) for n in range(1, 7)]
    print("totals", *(sum(z) for z in zip(*checks, strict=True)))
