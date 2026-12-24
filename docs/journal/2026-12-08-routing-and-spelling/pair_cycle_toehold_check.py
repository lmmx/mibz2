"""Weighted adjacency excess: comparable-pair criterion and primitive cyclic witnesses.
Standard library, reference semantics only. We exclude the wrap edge at the primary row.
"""

from collections import deque
from itertools import product
from random import Random


def paths(start, moves):
    seen = {start: ()}
    todo = deque([start])
    while todo:
        x = todo.popleft()
        for a, y in moves(x):
            if y not in seen:
                seen[y] = seen[x] + (a,)
                todo.append(y)
    return seen


def analyse(T, W):
    q, k = len(T), len(T[0])
    reach = [paths(s, lambda x: enumerate(T[x])) for s in range(q)]
    P = {(s, t) for s in reach[0] for t in reach[0] if t in reach[s] or s in reach[t]}

    def moves(x):
        s, t = x
        return [(a, (T[s][a], T[t][a])) for a in range(k) if (T[s][a], T[t][a]) in P]

    for s, t in sorted(P):
        # Orient the witness by chronological reachability.
        if t not in reach[s]:
            continue
        for a, y in moves((s, t)):
            if W[s][a] == W[t][a]:
                continue
            back = paths(y, moves)
            if (s, t) in back:
                return (s, t, reach[0][s], (a,) + back[s, t], reach[s][t]), None
    # No bad edge on any cycle: longest marked-path weight, from any start.
    best = {x: 0 for x in P}
    for _ in range(len(P)):
        new = best.copy()
        for (s, t), v in best.items():
            for a, y in moves((s, t)):
                new[y] = max(new[y], v + (W[s][a] != W[t][a]))
        if new == best:
            return None, max(best.values())
        best = new
    raise AssertionError("positive cycle")


def root(u):
    return next(
        u[:j] for j in range(1, len(u) + 1) if len(u) % j == 0 and u[:j] * (len(u) // j) == u
    )


def run(T, W, s, w):
    weights = []
    for a in w:
        weights.append(W[s][a])
        s = T[s][a]
    return s, weights


def score(T, W, w):
    n = len(w)
    doubled = w + w
    sa = sorted(range(n), key=lambda i: doubled[i : i + n])
    assert all(doubled[p : p + n] != doubled[q : q + n] for p, q in zip(sa, sa[1:])), (
        "not primitive"
    )
    L = [w[(p - 1) % n] for p in sa]
    _, weights = run(T, W, 0, w)
    wt = [weights[p - 1] if p else None for p in sa]
    r = 1 + sum(a != b for a, b in zip(L, L[1:]))
    e = sum(
        L[i] == L[i + 1] and wt[i] is not None and wt[i + 1] is not None and wt[i] != wt[i + 1]
        for i in range(n - 1)
    )
    return r, e, {p: i for i, p in enumerate(sa)}, weights


def primitive_mark(z, fixed, k):
    # A letter whose runs in the repeated root are bounded, separated by another.
    b = next(a for a in range(k) if z != (a,))
    c = next(a for a in range(k) if a != b)
    M = 2 * sum(map(len, fixed)) + 4 * len(z) + 3
    return (c,) + (b,) * M + (c,)


def witness(T, W, wit, K):
    s, t, alpha, u, v = wit
    k = len(T[0])
    z = root(u)
    p = len(z)
    assert run(T, W, 0, alpha)[0] == s and run(T, W, s, v)[0] == t
    assert run(T, W, s, u)[0] == s and run(T, W, t, u)[0] == t
    assert W[s][u[0]] != W[t][u[0]]
    if len(v) % p or v != z * (len(v) // p):
        mark = primitive_mark(z, (alpha, v, v, z * 2), k)
        w = alpha + u * K + v + u * K + v + z * 2 + mark
        r, e, rank, weights = score(T, W, w)
        a = len(alpha)
        b = a + len(u) * K + len(v)
        hulls = []
        for j in range(K - 1):
            x = a + j * len(u) + 1
            y = b + j * len(u) + 1
            assert weights[x - 1] != weights[y - 1]
            hulls.append(tuple(sorted((rank[x], rank[y]))))
        hulls.sort()
        assert all(x[1] < y[0] for x, y in zip(hulls, hulls[1:]))
        assert e >= K - 1 - (r - 1) - 2
        return "two-block", len(w), r, e
    # v is a power of the primitive root; the differing phases occur in one orbit.
    first = next(a for a in range(k) if a != z[0])
    mark = primitive_mark(z, (alpha, (first,)), k)
    w = alpha + z * K + (first,) + mark
    r, e, rank, weights = score(T, W, w)
    indices = [len(alpha) + j * p + 1 for j in range(K - 1)]
    order = [rank[x] for x in indices]
    assert order == sorted(order) or order == sorted(order, reverse=True)
    seq = [weights[x - 1] for x in indices]
    changes = sum(a != b for a, b in zip(seq, seq[1:]))
    assert e >= changes - (r - 1) - 2
    return "one-block", len(w), r, e


def verify(T, W, rng):
    wit, C = analyse(T, W)
    if wit:
        x = witness(T, W, wit, 16)
        y = witness(T, W, wit, 64)
        return x[0], x, y
    for _ in range(16):
        w = tuple(rng.randrange(len(T[0])) for _ in range(rng.randint(2, 40)))
        # Use a unique long run to make the test text primitive.
        w += primitive_mark((0, 1), (w,), len(T[0]))
        r, e, _, _ = score(T, W, w)
        assert e <= C * (r + 1), (T, W, C, r, e)
    return "bounded", None, None


def main():
    rng = Random(20261208)
    counts = {}
    examples = {}

    def add(T, W):
        typ, x, y = verify(T, W, rng)
        counts[typ] = counts.get(typ, 0) + 1
        if x and typ not in examples and y[3] > x[3]:
            examples[typ] = (T, W, x, y)

    for t in product(range(2), repeat=4):
        T = (t[:2], t[2:])
        for w in product((1, 2), repeat=4):
            add(T, (w[:2], w[2:]))
    for _ in range(800):
        q = rng.randint(2, 5)
        k = rng.randint(2, 4)
        T = tuple(tuple(rng.randrange(q) for _ in range(k)) for _ in range(q))
        W = tuple(tuple(rng.randrange(4) for _ in range(k)) for _ in range(q))
        add(T, W)
    print("automata", sum(counts.values()), counts, "failures 0")
    print(
        "bounded-case texts",
        16 * counts.get("bounded", 0),
        "constructed cyclic texts",
        2 * (sum(counts.values()) - counts.get("bounded", 0)),
    )
    for x in examples.values():
        print("example", x)
    # Individually reachable but mutually exclusive sinks.
    T = ((1, 2), (1, 1), (2, 2))
    W = ((1, 1), (1, 1), (2, 2))
    print("incomparable sinks", analyse(T, W))
    assert analyse(T, W)[0] is None
    # Aperiodic seen/unseen: a=0, b=1, c=2 (both separators exceed a).
    T = ((0, 1, 0), (1, 1, 1))
    W = ((1, 1, 1), (2, 1, 1))
    for K in (8, 16, 32, 64):
        w = (0,) * K + (1,) + (0,) * K + (2,)
        print("aperiodic", K, score(T, W, w)[:2])
    # Group cycle with zero total drift but unequal individual increments.
    T = ((1, 0), (0, 1))
    W = ((1, 1), (2, 1))
    for K in (8, 16, 32, 64):
        w = (0,) * K + (1,)
        print("zero drift", K, score(T, W, w)[:2])


if __name__ == "__main__":
    main()
