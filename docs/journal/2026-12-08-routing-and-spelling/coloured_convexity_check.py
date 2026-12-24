"""Coloured generalisation of the 14:11Z structural theorem, checked against the coloured adjacent-pair automaton."""

import random, itertools
from convex_fragmentation_check import reachable
from coloured_adjacent_pairs import adj_graph_c, minimise, allt


def structural_c2(D, col):
    s0, M, C = minimise(D, col)
    k = len(next(iter(M.values())))
    R = {p: reachable(M, p) for p in M}
    absorbing = lambda p: all(q == p for q in M[p])
    for p in M:
        if absorbing(p):
            continue
        scc = {q for q in R[p] if p in R[q]}
        inside = [a for a in range(k) if M[p][a] in scc]
        if not inside:
            continue  # transient
        if len(inside) > 1:
            return False  # SCC is not a simple cycle
        if any(C[q] != C[p] for q in scc):
            return False
        y = inside[0]
        for a in range(y):
            q = M[p][a]
            if not (absorbing(q) and C[q] == C[p]):
                return False
    # letters above the cycle letter, over each whole cycle, go to one absorbing state
    seen = set()
    for p in M:
        if absorbing(p) or p in seen:
            continue
        scc = {q for q in R[p] if p in R[q]}
        if len(scc) == 1 and p not in M[p]:
            continue
        seen |= scc
        above = set()
        for q in scc:
            y = [a for a in range(k) if M[q][a] in scc][0]
            above |= {M[q][a] for a in range(y + 1, k)}
        if len(above) > 1 or (above and not absorbing(next(iter(above)))):
            return False
    return True


def check(s, k, ncol, tables):
    bd = 0
    for D in tables:
        for col in itertools.product(range(ncol), repeat=s):
            a = adj_graph_c(D, col)
            bd += a
            if a != structural_c2(D, col):
                print("DISAGREE", D, col, a)
                return 1
    print(s, k, ncol, "tables", len(tables), "bounded", bd, "disagree 0")
    return 0


bad = (
    check(3, 2, 3, allt(3, 2))
    + check(2, 3, 2, allt(2, 3))
    + check(3, 3, 2, allt(3, 3))
    + check(4, 2, 2, allt(4, 2))
)
random.seed(2)
for s, k, c in [(5, 2, 2), (4, 3, 3), (6, 2, 2), (5, 3, 2)]:
    bad += check(
        s,
        k,
        c,
        [[tuple(random.randrange(s) for _ in range(k)) for _ in range(s)] for _ in range(2000)],
    )
print("total disagreements", bad)
