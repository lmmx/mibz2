"""Coloured adjacent-pair automaton (ChatGPT 14:11Z, accepting on differing colours) and colour-minimisation."""

import random, itertools
from collections import defaultdict
from convex_fragmentation_check import reachable


def adj_graph_c(D, col):
    # ChatGPT's adjacent-pair automaton, accepting on differing colours
    root = (0, 0)
    queue = [root]
    edges = {}
    seen = {root}
    acc = set()
    for z in queue:
        mode, *v = z
        if mode == 0:
            p = v[0]
            E = (
                [(0, q) for q in D[p]]
                + [(1, p, D[p][0])]
                + [(2, a, b) for a, b in zip(D[p], D[p][1:])]
            )
        elif mode == 1:
            a, b = v
            E = [z]
            if col[a] != col[b]:
                acc.add(z)
        else:
            a, b = v
            E = [(2, D[a][-1], b)]
            if col[a] != col[b]:
                acc.add(z)
        edges[z] = E
        for y in E:
            if y not in seen:
                seen.add(y)
                queue.append(y)
    rev = defaultdict(list)
    for z, E in edges.items():
        for y in E:
            rev[y].append(z)
    live = set(acc)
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


def minimise(D, col):
    R = sorted(reachable(D))
    k = len(D[0])
    part = {q: col[q] for q in R}
    while True:
        sig = {q: (part[q],) + tuple(part[D[q][a]] for a in range(k)) for q in R}
        ids = {s: i for i, s in enumerate(sorted(set(sig.values())))}
        new = {q: ids[sig[q]] for q in R}
        if len(set(new.values())) == len(set(part.values())):
            part = new
            break
        part = new
    cls = sorted(set(part.values()))
    rep = {c: min(q for q in R if part[q] == c) for c in cls}
    return (
        part[0],
        {c: tuple(part[D[rep[c]][a]] for a in range(k)) for c in cls},
        {c: col[rep[c]] for c in cls},
    )


def structural_c(D, col):
    s0, M, C = minimise(D, col)
    reach = lambda p: reachable(M, p)
    absorbing = lambda p: all(q == p for q in M[p])
    for p in M:
        if any(p in reach(q) for q in M[p] if q != p):
            return False
        if absorbing(p):
            continue
        loops = [a for a, q in enumerate(M[p]) if q == p]
        if not loops:
            continue
        if len(loops) > 1:
            return False
        y = loops[0]
        # letters below the loop letter must go to the absorbing state of p's own colour
        for a in range(y):
            q = M[p][a]
            if not (absorbing(q) and C[q] == C[p]):
                return False
        above = {M[p][a] for a in range(y + 1, len(M[p]))}
        if len(above) != 1:
            return False
        if not absorbing(next(iter(above))):
            return False
    return True


def check(s, k, ncol, tables):
    bad = 0
    bd = 0
    for D in tables:
        for col in itertools.product(range(ncol), repeat=s):
            a = adj_graph_c(D, col)
            b = structural_c(D, col)
            bd += a
            if a != b:
                bad += 1
                print("DISAGREE", D, col, a, b)
                return
    print(s, k, ncol, "tables", len(tables), "bounded", bd, "disagree", bad)


allt = lambda s, k: [
    [f[i : i + k] for i in range(0, s * k, k)] for f in itertools.product(range(s), repeat=s * k)
]
if __name__ == "__main__":
    check(3, 2, 3, allt(3, 2))
    check(2, 3, 2, allt(2, 3))
    check(3, 3, 2, allt(3, 3))
    random.seed(1)
    for s, k in [(4, 2), (5, 2), (4, 3)]:
        T = [[tuple(random.randrange(s) for _ in range(k)) for _ in range(s)] for _ in range(3000)]
        check(s, k, 2 if s > 4 else 3, T)
    # my 14:01 criterion fails at four states: p loops on 0, 1 -> r; r: 0 -> s (B), 1 -> t (A); s, t absorbing
    D = [(0, 1), (2, 3), (2, 2), (3, 3)]
    col = (0, 0, 1, 0)
    print(
        "p,r,s,t example bounded?", adj_graph_c(D, col), "coloured criterion", structural_c(D, col)
    )
