"""Finite checks for effect-quantales.md. Python 3.10+, beside tour_plan.py.

Run python3 quantale_check.py without -O. Imports the archived checker without
running its generator. No Rust build, decoder run or timing experiment.
"""
from itertools import combinations, product

import tour_plan as tour

L, D, X = range(3)
STATES = (L, D, X)
I = (L, D, X)
K = (D, D, X)
R = (L, X, X)


def then(f, g):
    return tuple(g[v] for v in f)


def join(f, g):
    return tuple(max(a, b) for a, b in zip(f, g))


def le(f, g):
    return join(f, g) == g


def worst(paths):
    # All uses have at least one feasible path.
    return tuple(max(column) for column in zip(*paths))


A = then(R, K)
F = then(K, R)
E = (I, K, R, A, F)


def failed(prefix, fragment, suffix):
    return suffix[fragment[prefix[L]]] == X


def residual(prefix, target):
    allowed = [f for f in E if le(then(prefix, f), target)]
    return worst(allowed) if allowed else None


def laws():
    assert len(set(E)) == 5
    assert set(E) == {f for f in product(STATES, repeat=3)
                      if tuple(sorted(f)) == f and all(i <= f[i] for i in STATES)}
    for f in E:
        assert join(f, f) == f and then(f, I) == then(I, f) == f
        square = then(f, f)
        assert then(square, f) == square and le(f, square) and le(I, square)
        for g in E:
            if le(f, g) and le(then(g, g), g):
                assert le(square, g)
            assert join(f, g) == join(g, f) and join(f, g) in E and then(f, g) in E
            bound = residual(f, g)
            assert (bound is not None) == le(f, g)
            assert bound is None or bound in E
            for h in E:
                assert le(then(f, h), g) == (bound is not None and le(h, bound))
                assert then(then(f, g), h) == then(f, then(g, h))
                assert join(join(f, g), h) == join(f, join(g, h))
                assert then(f, join(g, h)) == join(then(f, g), then(f, h))
                assert then(join(f, g), h) == join(then(f, h), then(g, h))
    assert then(A, A) == F and residual(K, A) == K and residual(K, I) is None
    print("5 maps, 125 law triples, 5 least stars, 25 residual queries")


def interpretations():
    def interval(f):
        return {(s, t) for s, t in product(STATES, repeat=2) if s <= t <= f[s]}

    assert interval(I) == {(s, s) for s in STATES}
    assert len({frozenset(interval(f)) for f in E}) == len(E)
    for f, g in product(E, repeat=2):
        first, second = interval(f), interval(g)
        assert interval(join(f, g)) == first | second
        assert interval(then(f, g)) == {(s, t) for s, u in first
                                        for v, t in second if u == v}
    print("25 interval interpretation pairs")


def contexts():
    signatures = []
    for name, f in zip("IKRAF", E):
        bits = "".join(str(int(failed(p, f, s))) for p, s in product((I, K), (I, R)))
        signatures.append(bits)
        print(name, bits)
    assert len(set(signatures)) == len(E)
    paths = [p for n in range(1, 6) for p in combinations(E, n)]
    for u, v in product(paths, repeat=2):
        assert worst(u + v) == join(worst(u), worst(v))
        assert worst([then(f, g) for f, g in product(u, v)]) == then(worst(u), worst(v))
    print(len(paths)**2, "pairs of nonempty branch sets")


def plans():
    for place, short in product((tour.PRIVATE, tour.EDGES), tour.Exit):
        plan = tour.plan(place, short)
        move, spell, finish = plan
        assert move.src == tour.INPUT and move.dst == spell.src
        effect = then(K if move.dst.region == tour.EDGES else I,
                      R if finish.short == tour.Exit.RETRY else I)
        try:
            tour.check(plan)
        except tour.Stale:
            assert effect[L] == X
            print(place.name, short.value, "reject")
        else:
            assert effect[L] != X
            size = sum(event[-1] for event in tour.interface(plan, 256, 256))
            assert size == 512 + place.width * 512
            print(place.name, short.value, "accept", size, "bytes")


def history():
    # Track just the three old positions demanded by the next match.
    window = 32768
    for capacity, physical in [(33088, 16), (32768, 16), (32768, 3), (32781, 16)]:
        overwritten = {(window + i) % capacity for i in range(physical)}
        bad = [j for j in range(3, 6) if then(K if j in overwritten else I, R)[L] == X]
        try:
            tour.upigz_check(capacity, physical)
        except tour.Stale:
            assert bad
        else:
            assert not bad
        print(capacity, physical, "stale demanded positions", bad)


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Run without -O")
    laws()
    interpretations()
    contexts()
    plans()
    history()
