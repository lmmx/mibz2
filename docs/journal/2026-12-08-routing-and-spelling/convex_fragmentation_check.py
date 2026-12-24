"""Ordered-state global convex-fragmentation criterion.

Compare the structural theorem to a separate adjacent-pair automaton test.
All states have distinct output colours; only states reachable from 0 matter.
Standard library only. Run with assertions enabled.
"""

from itertools import product
from collections import Counter, defaultdict


def reachable(D, s=0):
    R = {s}
    queue = [s]
    for x in queue:
        for y in D[x]:
            if y not in R:
                R.add(y)
                queue.append(y)
    return R


def structural(D):
    R = reachable(D)
    for p in R:
        if any(p in reachable(D, q) for q in D[p] if q != p):
            return False
        if all(q == p for q in D[p]):
            continue
        loops = [i for i, q in enumerate(D[p]) if q == p]
        if loops:
            if loops != [0]:
                return False
            q = D[p][1]
            if any(x != q for x in D[p][1:]) or any(x != q for x in D[q]):
                return False
    return True


def adj_graph(D):
    root = (0, 0)
    queue = [root]
    edges = {}
    seen = {root}
    accepts = set()
    for z in queue:
        mode, *v = z
        if mode == 0:
            p = v[0]
            E = [(0, q) for q in D[p]]
            E += [(1, p, D[p][0])]
            E += [(2, a, b) for a, b in zip(D[p], D[p][1:])]
        elif mode == 1:
            a, b = v
            E = [z]
            if a != b:
                accepts.add(z)
        else:
            a, b = v
            E = [(2, D[a][-1], b)]
            if a != b:
                accepts.add(z)
        edges[z] = E
        for y in E:
            if y not in seen:
                seen.add(y)
                queue.append(y)
    rev = defaultdict(list)
    for z, E in edges.items():
        for y in E:
            rev[y].append(z)
    live = set(accepts)
    Q = list(live)
    for y in Q:
        for z in rev[y]:
            if z not in live:
                live.add(z)
                Q.append(z)
    reach = {}
    for x in live:
        R = {x}
        Q = [x]
        for z in Q:
            for y in edges[z]:
                if y in live and y not in R:
                    R.add(y)
                    Q.append(y)
        reach[x] = R
    cyc = set()
    for x in live:
        C = {y for y in reach[x] if x in reach[y]}
        inner = sum(y in C for y in edges[x])
        if inner > 1:
            return False
        if inner:
            cyc.add(x)
    if any(y in cyc and x not in reach[y] for x in cyc for y in reach[x]):
        return False
    return True


def count_recurrence(D, d):
    G = [1] * len(D)
    last = list(range(len(D)))
    for i in range(d):
        new = []
        end = []
        for p, row in enumerate(D):
            new.append(
                1
                + sum(G[q] - 1 for q in row)
                + int(p != row[0])
                + sum(last[a] != b for a, b in zip(row, row[1:]))
            )
            end.append(last[row[-1]])
        G, last = new, end
    return G[0]


def exact_structural(D):
    from functools import lru_cache

    @lru_cache(None)
    def visit(p):
        row = D[p]
        if all(q == p for q in row):
            return (1, p)
        if p in row:
            return (2, row[1])
        children = [visit(q) for q in row]
        g = (
            1
            + sum(v[0] - 1 for v in children)
            + int(p != row[0])
            + sum(a[1] != b for a, b in zip(children, row[1:]))
        )
        return g, children[-1][1]

    return visit(0)[0]


def main():
    counts = Counter()
    for s, k in [(2, 2), (3, 2), (2, 3), (3, 3)]:
        for flat in product(range(s), repeat=s * k):
            D = [flat[i : i + k] for i in range(0, s * k, k)]
            a = structural(D)
            b = adj_graph(D)
            assert a == b, (D, a, b)
            if a:
                assert exact_structural(D) == count_recurrence(D, 2 * s + 2), D
            counts[s, k, a] += 1
    for s, k in [(2, 2), (3, 2), (2, 3), (3, 3)]:
        print(s, k, "bounded", counts[s, k, True], "unbounded", counts[s, k, False])
    print("tables", sum(counts.values()), "failures 0")


if __name__ == "__main__":
    main()
