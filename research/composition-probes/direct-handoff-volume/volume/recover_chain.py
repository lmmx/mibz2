#!/usr/bin/env python3
"""Round an integral set of earned pairs even when the suggested paths are fractional."""

from collections import Counter

import numpy as np
from scipy.optimize import Bounds, LinearConstraint, milp
from scipy.sparse import coo_matrix

from chain import Graph


def assignment(piece, allow, active):
    """Seek a coloring with the given positive rewards. Check every edge before using it."""
    g = Graph(piece, allow)
    parent = {a: a for a in g.nodes}

    def group(a):
        while a != parent[a]:
            parent[a] = parent[parent[a]]
            a = parent[a]
        return a

    paid = []
    for t in piece.terms:
        if active[t.start, t.end] > 1.0 - 1.0e-6:
            if t.start not in parent:
                return None
            parent[group(t.end)] = group(t.start)
            paid.append(t)
    if not paid or len({group(a) for a in g.start}) != len(g.start):
        return None
    labels = sorted({group(a) for a in g.nodes})
    # One color per entry. Each paid pair must receive one common color.
    variables = {(tag, s): j for j, (tag, s) in enumerate((a, b) for a in labels for b in g.start)}
    n = len(variables)
    lo = np.zeros(n)
    hi = np.ones(n)
    for s in g.start:
        lo[variables[group(s), s]] = 1
    r = []
    c = []
    w = []
    bot = []
    top = []

    def row(terms, lower, upper):
        for j, k in terms:
            r.append(len(bot))
            c.append(j)
            w.append(k)
        bot.append(lower)
        top.append(upper)

    for a in labels:
        row(((variables[a, s], 1) for s in g.start), 1, 1)

    reachable = {}
    for a in reversed(g.nodes):
        reachable[a] = set(g.child[a])
        for b in g.child[a]:
            reachable[a].update(reachable[b])
    for s in g.start:
        for v in allow:
            if v not in reachable[s]:
                hi[variables[group(v), s]] = 0
    if np.any(hi < lo):
        return None

    # Forbid any illegal consecutive pair on a color. Non-adjacent
    # choices on that color need at least one intermediate node.
    for a in g.nodes:
        children = set(g.child[a])
        for v in allow:
            if v <= a or v in children:
                continue
            mid = {group(x) for x in reachable[a] if v in reachable[x]}
            for s in g.start:
                u, j = variables[group(a), s], variables[group(v), s]
                if not hi[u] or not hi[j]:
                    continue
                terms = Counter([u, j])
                for b in mid:
                    terms[variables[b, s]] -= 1
                row(terms.items(), -np.inf, 1)
    mat = coo_matrix((w, (r, c)), shape=(len(bot), n)).tocsc()
    sol = milp(
        np.zeros(n),
        integrality=np.ones(n),
        bounds=Bounds(lo, hi),
        constraints=LinearConstraint(mat, bot, top),
        options={"node_limit": 20000},
    )
    if sol.x is None:
        return None
    x = {}
    for s in g.start:
        a = s
        for v in sorted(allow):
            if sol.x[variables[group(v), s]] > 0.5:
                if v in x or v not in g.child[a]:
                    return None
                x[v] = g.tail[a]
                a = v
    if set(x) != set(allow) or len(set(x.values())) != len(x):
        return None
    if piece.revenue(x) < sum(t.value for t in paid):
        return None
    return x
