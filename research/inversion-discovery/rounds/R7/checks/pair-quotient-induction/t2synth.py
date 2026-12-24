#!/usr/bin/env python3
"""Independent check of T2 (refinement monotonicity) and T1-general (cycle-invariant reweighting),
own implementation of right-end first-return elimination at the map level (not pq.py's linked lists).
Node = [a (top start), w, t (translation)]; image = [a+t, a+t+w)."""
import random, sys

def elim(nodes, M, m, wt=None):
    """right-end elimination until right end R <= m. wt: optional per-row weight list (len M) for decisions.
    Returns (steps, positions, trace)."""
    nodes = [list(x) for x in nodes]
    R = M; steps = 0; pos = []; trace = []
    W = None
    if wt is not None:
        W = [0]
        for v in wt: W.append(W[-1] + v)
    meas = (lambda lo, hi: hi - lo) if W is None else (lambda lo, hi: W[hi] - W[lo])
    while R > m:
        x = next(n for n in nodes if n[0] + n[1] == R)
        y = next(n for n in nodes if n[0] + n[2] + n[1] == R)
        steps += 1
        if x is y:
            nodes.remove(x); R -= x[1]; trace.append(0); pos.append(R); check_map(nodes, R); continue
        aw, bw = meas(R - x[1], R), meas(R - y[1], R)
        if aw <= bw:  # x's domain removed; part of y whose image lies in x's domain continues through x
            k = x[1]
            new = [y[0] + y[1] - k, k, y[2] + x[2]]
            y[1] -= k
            nodes.remove(x)
            if y[1] == 0: nodes.remove(y); trace.append(3)
            else: trace.append(1)
            nodes.append(new); R -= k
        else:  # bottom-last y's image removed; part of x maps into y's image region -> route x through... 
            k = y[1]
            # rows z with g(z) in [R-k,R) are y's domain; rows of x's domain tail [R-k,R) are removed.
            # first return: y's domain now continues by x on the tail part of x: x domain [R-k,R) removed,
            # y gets translation t_y + t_x restricted ... symmetric: new node = y composed with x-tail
            new = [y[0], k, y[2] + x[2]]
            x[1] -= k
            nodes.remove(y)
            nodes.append(new); R -= k; trace.append(2)
        pos.append(R)
        check_map(nodes, R)
    return steps, pos, trace

def check_map(nodes, M):
    img = sorted((n[0] + n[2], n[1]) for n in nodes); dom = sorted((n[0], n[1]) for n in nodes)
    x = 0
    for s, w in img: assert s == x; x += w
    x = 0
    for s, w in dom: assert s == x; x += w

def rand_iet(k, rng):
    ws = [rng.randint(1, 12) for _ in range(k)]
    perm = list(range(k)); rng.shuffle(perm)
    a = [0]*k; x = 0
    for i in range(k): a[i] = x; x += ws[i]
    b = [0]*k; x = 0
    for j in perm: b[j] = x; x += ws[j]
    return [[a[i], ws[i], b[i]-a[i]] for i in range(k)], x

def refine(nodes, rng, p):
    out = []
    for a, w, t in nodes:
        cuts = sorted(c for c in range(1, w) if rng.random() < p)
        prev = 0
        for c in cuts + [w]:
            out.append([a + prev, c - prev, t]); prev = c
    return out

def g_of(nodes, M):
    g = [None]*M
    for a, w, t in nodes:
        for z in range(a, a+w): g[z] = z + t
    return g

rng = random.Random(int(sys.argv[1]) if len(sys.argv) > 1 else 7)
trials = fewer = equal = more = sup_fail = w_fail = 0
for it in range(4000):
    k = rng.randint(2, 9)
    C, M = rand_iet(k, rng)
    m = rng.randint(1, M - 1)
    sc, pc, tc = elim(C, M, m)
    F = refine(C, rng, rng.choice([0.05, 0.2, 0.5]))
    sf, pf, tf = elim(F, M, m)
    trials += 1
    if sf < sc: fewer += 1
    elif sf == sc: equal += 1
    else: more += 1
    if not set(p for p in pc if p > m) <= set(pf): sup_fail += 1
    # T1 general: cycle-invariant random weights in {1,2,3}
    g = g_of(C, M); cyc = [-1]*M; wt = [0]*M
    for s in range(M):
        if cyc[s] < 0:
            v = rng.randint(1, 3); z = s
            while cyc[z] < 0: cyc[z] = s; wt[z] = v; z = g[z]
    sw, pw, tw = elim(C, M, m, wt)
    if tw != tc or pw != pc: w_fail += 1
print(dict(trials=trials, fewer=fewer, equal=equal, more=more, positions_superset_fail=sup_fail,
           weighted_trace_mismatch=w_fail))
