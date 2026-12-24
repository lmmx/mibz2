"""Decision-code tree growth and static RLE1 head-run shell index.
Standard library; assertions required. No timing or primary-corpus claims.
A right-ideal observation uses colour 0 before deciding, and absorbing
nonzero colours after deciding. Permanently undecided states are pruned.
"""

from itertools import product, permutations
from collections import Counter
from functools import lru_cache
from random import Random
from bisect import bisect_right
import json


def reach(D, roots):
    seen = set(roots)
    todo = list(seen)
    for x in todo:
        for y in D[x]:
            if y not in seen:
                seen.add(y)
                todo.append(y)
    return seen


def reverse(D):
    R = [[] for _ in D]
    for p, row in enumerate(D):
        for q in row:
            R[q].append(p)
    return R


def components(D, live):
    R = reverse(D)
    remaining = set(live)
    C = []
    while remaining:
        p = min(remaining)
        c = reach(D, [p]) & reach(R, [p]) & remaining
        C.append(c)
        remaining -= c
    return C


def cycles_and_heights(D, live):
    if not live:
        return False, 0, {}
    C = components(D, live)
    idx = {u: i for i, c in enumerate(C) for u in c}
    pred = [set() for c in C]
    cyc = []
    branch = False
    for i, c in enumerate(C):
        multiplicity = [sum(v in c for v in D[u]) for u in c]
        cyc.append(int(any(multiplicity)))
        if cyc[-1] and any(m != 1 for m in multiplicity):
            branch = True
        for u in c:
            for v in D[u]:
                if v in live and idx[v] != i:
                    pred[idx[v]].add(i)

    @lru_cache(None)
    def height(i):
        return cyc[i] + max((height(j) for j in pred[i]), default=0)

    h = {u: height(i) for u, i in idx.items()}
    return branch, max(h.values()), h


def undecided(D, n):
    # The first n states have colour 0, and the others are distinct sinks.
    # An unreachable decision or a permanently undecided subtree is harmless.
    return set(range(n)) & reach(D, [0]) & reach(reverse(D), range(n, len(D)))


def proposed(D, n):
    U = undecided(D, n)
    k = len(D[0])
    s = len(D)
    branch, H, h = cycles_and_heights(D, U)
    col = tuple([0] * n + list(range(1, s - n + 1)))
    lo = list(col)
    hi = list(col)
    for _ in range(s + 1):
        lo, hi = [lo[r[0]] for r in D], [hi[r[-1]] for r in D]
    # For this decision model, extreme rays stabilise, not just cycle.
    assert lo == [lo[r[0]] for r in D] and hi == [hi[r[-1]] for r in D]
    persistent = {p for p in U if any(hi[a] != lo[b] for a, b in zip(D[p], D[p][1:]))}
    m = "exp" if branch else max([0, H - 1] + [h[p] for p in persistent])
    return m, H, U, persistent


def reference(D, n=None, colour=None):
    # Each path selects the common prefix and the first divergence of an
    # adjacent pair. Thereafter the left word takes maximum letters and the
    # right word minimum letters. Accept precisely on a colour change.
    nodes = [(0, 0)]
    index = {nodes[0]: 0}
    E = []
    target = set()
    col = tuple(colour) if colour is not None else tuple([0] * n + list(range(1, len(D) - n + 1)))
    for i, node in enumerate(nodes):
        if node[0] == 0:
            row = D[node[1]]
            nxt = [(0, q) for q in row] + [(1, x, y) for x, y in zip(row, row[1:])]
        else:
            _, x, y = node
            if col[x] != col[y]:
                target.add(i)
            nxt = [(1, D[x][-1], D[y][0])]
        e = []
        for v in nxt:
            if v not in index:
                index[v] = len(nodes)
                nodes.append(v)
            e.append(index[v])
        E.append(e)
    live = reach(E, [0]) & reach(reverse(E), target)
    branch, H, _ = cycles_and_heights(E, live)
    return "exp" if branch else max(0, H - 1)


def run_count(seq):
    return 1 + sum(a != b for a, b in zip(seq, seq[1:]))


def check_floor(D, n, depth):
    _, _, U, _ = proposed(D, n)
    k = len(D[0])
    N = len(D)
    col = [0] * n + list(range(1, N - n + 1))
    states = [0]
    g = [0] * N
    lo = col[:]
    hi = col[:]
    live = [0] * N
    live[0] = int(0 in U)
    K = 1
    checks = 0
    for d in range(depth + 1):
        assert run_count([col[s] for s in states]) == 1 + g[0]

        # Truncated decision code: stop in a constant cone or at depth d.
        def walk(p, r):
            if not r or p not in U:
                return [(col[p], k**r)]
            return [item for q in D[p] for item in walk(q, r - 1)]

        leaves = walk(0, d)
        assert len(leaves) == K and sum(z[1] for z in leaves) == len(states)
        assert run_count([z[0] for z in leaves]) == 1 + g[0]
        assert [c for c, w in leaves for _ in range(w)] == [col[s] for s in states]
        checks += 1
        if d == depth:
            break
        states = [q for p in states for q in D[p]]
        K += (k - 1) * sum(live)
        live2 = [0] * N
        for p in U:
            for q in D[p]:
                if q in U:
                    live2[q] += live[p]
        live = live2
        g = [sum(g[q] for q in r) + sum(hi[x] != lo[y] for x, y in zip(r, r[1:])) for r in D]
        lo, hi = [lo[r[0]] for r in D], [hi[r[-1]] for r in D]
    return checks


def head_index(L, cap):
    """Return sorted disjoint (start,end,capped_head_length) bands.
    Build using only bucket boundaries and rank at interval endpoints.
    The explicit rank arrays are an oracle in this reference, not a proposed
    real data structure or its construction cost.
    """
    A = sorted(set(L))
    n = len(L)
    records = []
    C = 0
    queries = 0
    for b in A:
        occ = [0]
        for x in L:
            occ.append(occ[-1] + (x == b))
        lo = C
        hi = C + occ[-1]
        m = 1
        C = hi
        left = []
        right = []
        core = []
        base = lo
        while m < cap:
            a, z = base + occ[lo], base + occ[hi]
            queries += 2
            assert lo <= a <= z <= hi
            if a == lo and z == hi:
                core = [(lo, hi, cap)]
                break
            if a == z:
                core = [(lo, hi, m)]
                break
            if lo < a:
                left.append((lo, a, m))
            if z < hi:
                right.append((z, hi, m))
            lo, hi = a, z
            m += 1
        else:
            core = [(lo, hi, cap)]
        records.extend(left + core + right[::-1])
    assert C == n and records[0][0] == 0 and records[-1][1] == n
    assert all(x[1] == y[0] for x, y in zip(records, records[1:]))
    return records, queries


def lf(L):
    F = sorted(L)
    p = [0] * len(L)
    psi = sorted(range(len(L)), key=L.__getitem__)
    for i, j in enumerate(psi):
        p[j] = i
    return F, p, psi


def direct_head(F, psi, x, cap):
    c = F[x]
    m = 1
    while m < cap:
        x = psi[x]
        if F[x] != c:
            break
        m += 1
    return m


def check_head(L, cap):
    F, p, psi = lf(L)
    bands, q = head_index(L, cap)
    calls = 0
    for l, h, m in bands:
        for x in range(l, h):
            assert m == direct_head(F, psi, x, cap), (L, cap, x, m)
            for d in range(1, cap + 1):
                assert min(m, d) == direct_head(F, psi, x, d)
                calls += 1
    return calls


def cyclic_bwt(t):
    n = len(t)
    p = sorted(range(n), key=lambda i: t[i])
    r = [0] * n
    for j in range(1, n):
        r[p[j]] = r[p[j - 1]] + (t[p[j]] != t[p[j - 1]])
    k = 1
    while k < n and r[p[-1]] != n - 1:
        p.sort(key=lambda i: (r[i], r[(i + k) % n]))
        s = [0] * n
        for j in range(1, n):
            a, b = p[j - 1], p[j]
            s[b] = s[a] + ((r[a], r[(a + k) % n]) != (r[b], r[(b + k) % n]))
        r = s
        k *= 2
    return tuple(t[(i - 1) % n] for i in p)


def generic_profile(D, col):
    ever = set()
    for p, row in enumerate(D):
        for x, y in zip(row, row[1:]):
            seen = set()
            while (x, y) not in seen:
                if col[x] != col[y]:
                    ever.add(p)
                    break
                seen.add((x, y))
                x, y = D[x][-1], D[y][0]
    live = reach(D, [0]) & reach(reverse(D), ever)
    branch, H, h = cycles_and_heights(D, live)
    return branch, H, sorted(p for p in h if h[p] == H)


def eventual_signatures(D, col, a, z):
    # At time s both single-letter trajectories are on cycles. A pair of
    # them repeats within s**2 steps, so these signatures are exact.
    s = len(D)
    out = []
    for letter in (a, z):
        sig = []
        for p in range(s):
            for _ in range(s):
                p = D[p][letter]
            w = []
            for _ in range(s * s):
                w.append(col[p])
                p = D[p][letter]
            sig.append(tuple(w))
        out.append(sig)
    return out


def euler_exists(edges, start, end):
    if not edges:
        return start == end
    V = {v for e in edges for v in e} | {start, end}
    I = Counter(y for x, y in edges)
    O = Counter(x for x, y in edges)
    if any(O[v] - I[v] != (v == start) - (v == end) for v in V):
        return False
    adj = {v: set() for v in V}
    for x, y in edges:
        adj[x].add(y)
        adj[y].add(x)
    seen = {start}
    todo = [start]
    for v in todo:
        for w in adj[v] - seen:
            seen.add(w)
            todo.append(w)
    return seen == V


def best_order_degree(D, col):
    k = len(D[0])
    branch, H, P = generic_profile(D, col)
    if branch:
        return "exp"
    if not H:
        return 0
    for a, z in permutations(range(k), 2):
        lo, hi = eventual_signatures(D, col, a, z)
        edges = [(tuple(lo[D[p][x]] for p in P), tuple(hi[D[p][x]] for p in P)) for x in range(k)]
        if euler_exists(
            [e for i, e in enumerate(edges) if i not in (a, z)], edges[a][1], edges[z][0]
        ):
            return H - 1
    return H


def check_euler():
    rng = Random(87421)
    tests = orders = 0
    cases = Counter()
    for _ in range(1600):
        s = rng.randint(2, 7)
        k = rng.randint(2, 5)
        if _ < 800:
            D = [tuple(rng.randrange(s) for _ in range(k)) for _ in range(s)]
            col = [rng.randrange(3) for _ in range(s)]
        elif _ < 1200:
            # At most one within-SCC self-loop; terminal colours may vary.
            D = []
            for p in range(s):
                if p == s - 1:
                    D.append((p,) * k)
                    continue
                r = [rng.randrange(p + 1, s) for _ in range(k)]
                if rng.randrange(2):
                    r[rng.randrange(k)] = p
                D.append(tuple(r))
            col = [rng.randrange(3) for _ in range(s)]
        else:
            # Right-ideal decision model with one or zero recurrent letter
            # per undecided state and two distinct absorbing colours.
            n = s
            D = []
            for p in range(n):
                r = [rng.randrange(p + 1, n + 2) for _ in range(k)]
                if rng.randrange(2):
                    r[rng.randrange(k)] = p
                D.append(tuple(r))
            D.extend([(n,) * k, (n + 1,) * k])
            col = [0] * n + [1, 2]
        predicted = best_order_degree(D, col)
        values = []
        for pi in permutations(range(k)):
            R = [tuple(row[i] for i in pi) for row in D]
            values.append(reference(R, colour=col))
            orders += 1
        observed = (
            "exp" if all(x == "exp" for x in values) else min(x for x in values if x != "exp")
        )
        assert predicted == observed, (D, col, predicted, observed)
        assert all(x == "exp" for x in values) or all(x != "exp" for x in values)
        cases[(predicted, len(set(values)) > 1)] += 1
        tests += 1
    print("Euler order optimisation", tests, "automata", orders, "orders", dict(cases), flush=True)


def main():
    count = 0
    summary = Counter()
    for n, c, k in [(1, 1, 2), (1, 2, 3), (2, 2, 2), (2, 2, 3), (3, 2, 2)]:
        for flat in product(range(n + c), repeat=n * k):
            D = [flat[i : i + k] for i in range(0, n * k, k)] + [(i,) * k for i in range(n, n + c)]
            m, H, _, _ = proposed(D, n)
            assert m == reference(D, n), (D, n, m)
            summary[m] += 1
            count += 1
    print("exhaustive decision automata", count, "degrees", dict(summary), flush=True)
    rng = Random(20261208)
    checks = 0
    for _ in range(1500):
        n = rng.randint(1, 8)
        c = rng.randint(1, 3)
        k = rng.randint(2, 4)
        D = [tuple(rng.randrange(n + c) for _ in range(k)) for _ in range(n)] + [
            (i,) * k for i in range(n, n + c)
        ]
        assert proposed(D, n)[0] == reference(D, n)
        checks += check_floor(D, n, 5)
    print("random decision automata", 1500, "direct floor/cylinder checks", checks, flush=True)
    D = [(0, 1, 2), (1, 1, 1), (2, 2, 2)]
    for order in [(0, 1, 2), (1, 0, 2)]:
        R = [tuple(row[i] for i in order) for row in D]
        print("same decision code under order", order, "degree,H", proposed(R, 1)[:2])
    total = cols = 0
    for q, n in [(2, 8), (3, 5)]:
        for d in range(1, n + 1):
            for L in product(range(q), repeat=d):
                total += check_head(L, d + 2)
                cols += 1
    for _ in range(500):
        d = rng.randint(1, 180)
        q = rng.randint(1, 10)
        L = tuple(rng.randrange(q) for _ in range(d))
        cap = rng.randint(1, 30)
        total += check_head(L, cap)
        cols += 1
    print("head index columns", cols, "row-depth comparisons", total, flush=True)
    # Verify exact head-phase spine counts without materialising big floors.
    hchecks = 0
    for q, top in [(2, 12), (3, 8), (4, 6)]:
        for d in range(1, top + 1):
            labels = []
            for w in product(range(q), repeat=d):
                m = next((i for i, x in enumerate(w) if x != w[0]), d)
                labels.append((w[0], m % 5))
            assert run_count(labels) == 2 * (q - 1) * d - q + 2
            hchecks += 1
    print("complete head-phase floors", hchecks)
    rng = Random(42)
    t = json.dumps(
        [
            {
                "id": "Q" + str(i),
                "claim": "Q"
                + str(i % 13)
                + "$"
                + "".join(rng.choice("0123456789abcdef") for _ in range(32)),
                "type": "statement",
            }
            for i in range(350)
        ],
        separators=(",", ":"),
    )
    L = cyclic_bwt(t)
    lo = sum(c < '"' for c in L)
    hi = sum(c < "2" for c in L)
    F, P, psi = lf(L)
    floor = [(P[b], (L[b],)) for b in range(lo, hi)]
    floor = sorted((x, w) for x, w in floor if not lo <= x < hi)
    maxdepth = 1
    pieces = 0
    head_runs = 0
    observed = 0
    phase_runs = 0
    all_floors = []
    while floor:
        all_floors.append(floor)
        d = len(floor[0][1])
        maxdepth = max(maxdepth, d)
        # Distinct histories, adjacent equal histories form one piece here.
        words = [w for x, w in floor]
        distinct = [w for i, w in enumerate(words) if not i or words[i - 1] != w]
        pieces += len(distinct)
        labels = []
        phases = []
        for w in distinct:
            m = next((i for i, x in enumerate(w) if x != w[0]), d)
            labels.append((w[0], m))
            phases.append((w[0], m % 5))
        head_runs += run_count(labels)
        phase_runs += run_count(phases)
        observed += len(floor)
        floor = sorted((P[x], (L[x],) + w) for x, w in floor if not lo <= P[x] < hi)
    bands, queries = head_index(L, maxdepth + 1)
    starts = [a for a, b, m in bands]
    for floor in all_floors:
        for x, w in floor:
            m = bands[bisect_right(starts, x) - 1][2]
            assert F[x] == w[0] and min(m, len(w)) == next(
                (i for i, c in enumerate(w) if c != w[0]), len(w)
            )
    print(
        "synthetic n",
        len(L),
        "alphabet",
        len(set(L)),
        "max exterior depth",
        maxdepth,
        "static bands",
        len(bands),
        "endpoint rank queries",
        queries,
        "floor rows",
        observed,
        "history runs",
        pieces,
        "head-length runs",
        head_runs,
        "head-phase runs",
        phase_runs,
    )
    check_euler()
    print("all assertions passed")


if __name__ == "__main__":
    main()
