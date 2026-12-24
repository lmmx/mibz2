"""Structural criterion for bounded fragmentation on complete equal-length floors.
Standard library only. No corpus data or timings. Run with assertions enabled.
Reference: synchronous adjacent-pair path graph. New criterion: original
transition multigraph and two extreme-letter maps.
"""

from collections import Counter
from itertools import product, permutations
from random import Random


def reachable(E, starts):
    seen = set(starts)
    todo = list(seen)
    for u in todo:
        for v in E[u]:
            if v not in seen:
                seen.add(v)
                todo.append(v)
    return seen


def reverse(E):
    R = [[] for _ in E]
    for u, row in enumerate(E):
        for v in row:
            R[v].append(u)
    return R


def scc(E, live):
    # Small reference implementation, not a linear-time SCC algorithm.
    todo = set(live)
    groups = []
    rev = reverse(E)
    while todo:
        u = next(iter(todo))
        C = reachable(E, [u]) & reachable(rev, [u]) & todo
        todo -= C
        groups.append(C)
    return groups


def graph_info(E, start, targets):
    live = reachable(E, [start]) & reachable(reverse(E), targets)
    cycles = []
    for C in scc(E, live):
        counts = [sum(v in C for v in E[u]) for u in C]
        if any(counts):
            cycles.append(C)
            if any(c != 1 for c in counts):
                return False, cycles, live
    for C in cycles:
        R = reachable(E, C)
        if any(C != D and R & D for D in cycles):
            return False, cycles, live
    return True, cycles, live


def defects(D, colour):
    """Mark states with a boundary discrepancy at some/infinitely many depths."""
    ever, recur = set(), set()
    for p, row in enumerate(D):
        for x, y in zip(row, row[1:]):
            order = []
            seen = {}
            while (x, y) not in seen:
                seen[x, y] = len(order)
                order.append((x, y))
                x, y = D[x][-1], D[y][0]
            mismatch = [colour[a] != colour[b] for a, b in order]
            if any(mismatch):
                ever.add(p)
            if any(mismatch[seen[x, y] :]):
                recur.add(p)
    return ever, recur


def structural(D, colour):
    ever, recur = defects(D, colour)
    ok, cycles, live = graph_info(D, 0, ever)
    if not ok:
        return False
    return not any(reachable(D, C) & recur for C in cycles)


def reference(D, colour):
    # Paths in bijection with adjacent pairs of different colours.
    root = (0, 0)
    nodes = [root]
    idx = {root: 0}
    E = []
    accept = set()
    for node in nodes:
        if node[0] == 0:
            p = node[1]
            row = D[p]
            succ = [(0, x) for x in row] + [(1, x, y) for x, y in zip(row, row[1:])]
        else:
            _, x, y = node
            if colour[x] != colour[y]:
                accept.add(idx[node])
            succ = [(1, D[x][-1], D[y][0])]
        out = []
        for v in succ:
            if v not in idx:
                idx[v] = len(nodes)
                nodes.append(v)
            out.append(idx[v])
        E.append(out)
    return graph_info(E, 0, accept)[0]


def recurrence(D, colour, n):
    """Return G(A^d) for every depth 0..n."""
    g = [0] * len(D)
    lo = list(colour)
    hi = list(colour)
    ans = [1]
    for _ in range(n):
        g2 = [
            sum(g[q] for q in row) + sum(hi[a] != lo[b] for a, b in zip(row, row[1:])) for row in D
        ]
        lo, hi = [lo[row[0]] for row in D], [hi[row[-1]] for row in D]
        g = g2
        ans.append(1 + g[0])
    return ans


def direct(D, colour, d):
    labels = []
    for w in product(range(len(D[0])), repeat=d):
        p = 0
        for a in w:
            p = D[p][a]
        labels.append(colour[p])
    return 1 + sum(x != y for x, y in zip(labels, labels[1:]))


def degree(D, colour):
    """Polynomial degree on some arithmetic progression, or 'exponential'."""
    ever, recur = defects(D, colour)
    live = reachable(D, [0]) & reachable(reverse(D), ever)
    if not live:
        return 0
    C = scc(D, live)
    idx = {u: i for i, c in enumerate(C) for u in c}
    edges = [set() for c in C]
    cycle = []
    for i, c in enumerate(C):
        counts = [sum(v in c for v in D[u]) for u in c]
        if any(counts) and any(x != 1 for x in counts):
            return "exponential"
        cycle.append(int(any(counts)))
        for u in c:
            edges[i].update(idx[v] for v in D[u] if v in live and idx[v] != i)
    from functools import lru_cache

    @lru_cache(None)
    def h(i):
        if i == idx[0]:
            return cycle[i]
        return cycle[i] + max(h(j) for j, e in enumerate(edges) if i in e)

    return max([0] + [h(idx[p]) - 1 for p in ever & live] + [h(idx[p]) for p in recur & live])


def main():
    C = Counter()
    direct_checks = 0
    for s, k, c in [(2, 2, 2), (2, 3, 2), (3, 2, 2), (3, 2, 3), (3, 3, 2)]:
        for flat in product(range(s), repeat=s * k):
            D = [flat[i : i + k] for i in range(0, s * k, k)]
            for colour in product(range(c), repeat=s):
                a = structural(D, colour)
                b = reference(D, colour)
                assert a == b, (D, colour, a, b)
                assert a == (degree(D, colour) == 0), (D, colour, a)
                C[s, k, c, a] += 1
        print(s, k, c, "bounded", C[s, k, c, True], "unbounded", C[s, k, c, False], flush=True)
    rng = Random(20261208)
    for _ in range(2000):
        s = rng.randrange(2, 9)
        k = rng.randrange(2, 5)
        D = [[rng.randrange(s) for _ in range(k)] for _ in range(s)]
        colour = [rng.randrange(3) for _ in range(s)]
        a = structural(D, colour)
        assert a == reference(D, colour) == (degree(D, colour) == 0)
        for d, g in enumerate(recurrence(D, colour, 5)):
            assert direct(D, colour, d) == g
            direct_checks += 1
    print(
        "exhaustive",
        sum(C.values()),
        "random",
        2000,
        "direct floor comparisons",
        direct_checks,
        "failures 0",
    )
    examples = [
        ("parity", [(1, 1), (0, 0)], (0, 1)),
        ("capped count", [(0, 1), (1, 2), (2, 2)], (0, 1, 2)),
        ("last bit", [(0, 1), (0, 1)], (0, 1)),
        ("first bit", [(1, 2), (1, 1), (2, 2)], (0, 1, 2)),
    ]
    for label, D, col in examples:
        print(
            label,
            "defects",
            defects(D, col),
            "degree",
            degree(D, col),
            "G0..12",
            recurrence(D, col, 12),
        )


def check_orders():
    D = [(0, 1, 2), (1, 1, 1), (2, 2, 2)]
    c = (0, 1, 2)
    for pi in [(0, 1, 2), (1, 0, 2)]:
        R = [tuple(row[i] for i in pi) for row in D]
        print("order", pi, "degree", degree(R, c), "G", recurrence(R, c, 8))
    rng = Random(20261208)
    count = 0
    for _ in range(1000):
        s = rng.randrange(2, 8)
        k = rng.randrange(2, 5)
        D = [tuple(rng.randrange(s) for j in range(k)) for i in range(s)]
        c = tuple(rng.randrange(3) for i in range(s))
        live0 = None
        degrees = []
        for pi in permutations(range(k)):
            R = [tuple(row[j] for j in pi) for row in D]
            e, _ = defects(R, c)
            live = reachable(R, [0]) & reachable(reverse(R), e)
            if live0 is None:
                live0 = live
            assert live0 == live
            degrees.append(degree(R, c))
            count += 1
        assert all(x == "exponential" for x in degrees) or (
            "exponential" not in degrees and max(degrees) - min(degrees) <= 1
        )
    print("order permutations checked", count)


def check_rle1():
    # Immediate output and exit jointly distinguish every input byte,
    # independently of the earlier word and its entering state.
    states = [None] + [(a, i) for a in range(256) for i in range(1, 5)]

    def step(s, x):
        if s is not None and s[1] == 4:
            return None, x
        return (x, s[1] + 1 if s is not None and s[0] == x else 1), 1

    for s in states:
        assert len({step(s, x) for x in range(256)}) == 256
        for w in [(0, 1, 0), (1, 0, 1)]:
            t = s
            for a in w:
                t, _ = step(t, a)
            assert t == (w[-1], 1)
    print(
        "RLE1 local distinctions checked", len(states) * 256, "reset trajectories", 2 * len(states)
    )


if __name__ == "__main__":
    main()
    check_orders()
    check_rle1()
