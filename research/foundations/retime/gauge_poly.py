"""Indicator formulation and fractional lower bounds, independent of the reduction."""

import sys
from collections import Counter

import numpy as np
from scipy.optimize import Bounds, LinearConstraint, milp
from scipy.sparse import coo_matrix

from fixed_gauge import witness


def optimum(g, seconds=30, pin=False, integral=True, contracted=True):
    if contracted and not pin:
        names = {v: i for i, v in enumerate(sorted(g.multi))}
        n = len(names)
        mass = Counter((names[u], names[v], d) for u, v, d, *_ in g.chains)
        P = [g.P[v] for v in names]
        F = [g.F[v] for v in names]
    else:
        n = len(g.lab)
        P = [g.common(v, False) for v in range(n)]
        F = [g.common(v, True) for v in range(n)]
        mass = {(u, v, 1): w for (u, v), w in g.mass.items()}
        if pin:
            P[g.run[0]] = F[g.run[0]] = 0
    ids, col, vals, low, high = [], [], [], [], []

    def row(entries, l, h):
        for j, x in entries:
            ids.append(len(low))
            col.append(j)
            vals.append(x)
        low.append(l)
        high.append(h)

    inf = np.inf
    c = []
    cuts = []
    for u in range(n):
        z = {t: len(c) + t + P[u] for t in range(-P[u], F[u] + 1)}
        c.extend([0] * len(z))
        cuts.append(z)
        row([(j, 1) for j in z.values()], 1, 1)
    real = len(c)
    for (u, v, d), w in mass.items():
        if u == v:
            continue
        for k, i in cuts[u].items():
            if k - d in cuts[v]:
                j = cuts[v][k - d]
                y = len(c)
                c.append(-w)
                row([(y, 1), (i, -1)], -inf, 0)
                row([(y, 1), (j, -1)], -inf, 0)
            if k - d > min(cuts[v]):
                # Pr(T_u >= k) <= Pr(T_v >= k-d).
                row(
                    [(j, 1) for t, j in cuts[u].items() if t >= k]
                    + [(j, -1) for t, j in cuts[v].items() if t >= k - d],
                    -inf,
                    0,
                )
    matrix = coo_matrix((vals, (ids, col)), shape=(len(low), len(c))).tocsc()
    r = milp(
        c,
        integrality=np.array([int(integral)] * real + [0] * (len(c) - real)),
        bounds=Bounds(0, 1),
        constraints=LinearConstraint(matrix, low, high),
        options={"time_limit": seconds, "mip_rel_gap": 0.0},
    )
    if r.fun is None:
        print("no assignment", r.message, flush=True)
        return None
    total = sum(mass.values())
    upper = total + r.fun
    if not integral:
        return upper
    lower = total + r.mip_dual_bound
    t = [max(z, key=lambda k: r.x[z[k]]) for z in cuts]
    assert all(t[u] <= d + t[v] for u, v, d in mass)
    cost = sum(w for (u, v, d), w in mass.items() if t[u] != d + t[v])
    print(
        "graph",
        n,
        len(mass),
        "variables",
        real,
        len(c) - real,
        "cost",
        cost,
        "lower",
        round(lower, 4),
        "nodes",
        r.mip_node_count,
        flush=True,
    )
    if cost < lower + 0.999:
        return cost
    return None


def trial(t, pin=False, seconds=30):
    g, h = witness(t, compact=(len(t) > 6))
    m = len(t)
    cut = max(
        sum(((x >> t[i]) ^ (x >> t[(i + 1) % m])) & 1 for i in range(m))
        for x in range(1 << len(set(t)))
    )
    a = optimum(g, seconds, pin, contracted=False)
    b = optimum(h, seconds, pin, contracted=False)
    print(
        "tour",
        t,
        "pin",
        pin,
        "cut",
        cut,
        "predicted difference",
        4 * m - cut // 2,
        "costs",
        a,
        b,
        flush=True,
    )
    if a is not None and b is not None:
        assert b - a == 4 * m - cut // 2
        return True
    return False


if __name__ == "__main__":
    if len(sys.argv) > 1:
        trial(tuple(map(int, sys.argv[1])), bool(int(sys.argv[2])), float(sys.argv[3]))
    else:
        for t, pin in [
            ("00", 0),
            ("0101", 0),
            ("0011", 1),
            ("012012", 0),
            ("012102", 1),
            ("0123402413", 0),
            ("0123402413", 1),
        ]:
            assert trial(tuple(map(int, t)), bool(pin), 600)
