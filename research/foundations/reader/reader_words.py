"""On two orders of the same cells, minimize the number of eight-byte
words requiring assembly. Direct means one consecutive eight-byte load."""

import csv, sys
from collections import defaultdict


def labels(w, order):
    u = 0
    total = sum(w) // 8 * 8
    edges = {}
    for x, y in zip(order, order[1:]):
        u += w[x]
        if u % 8 and u < total:
            edges[x, y] = u // 8
    return edges


def constraint(left, right):
    # Vertices are (target side, word ordinal)
    edges = defaultdict(set)
    departures = {x: (y, r) for (x, y), r in left.items()}
    arrivals = {y: (x, r) for (x, y), r in left.items()}

    def add(a, b):
        u, v = (0, a), (1, b)
        edges[u].add(v)
        edges[v].add(u)

    for (x, y), r in right.items():
        if x in departures and y != departures[x][0]:
            add(departures[x][1], r)
        if y in arrivals and x != arrivals[y][0]:
            add(arrivals[y][1], r)
    return edges


def ways(edges):
    # All minimal vertex covers for each connected component.
    remain = set(edges)
    while remain:
        v = min(remain)
        cc = set([v])
        stack = [v]
        while stack:
            here = stack.pop()
            for w in edges[here]:
                if w not in cc:
                    cc.add(w)
                    stack.append(w)
        remain -= cc
        small = min([sorted(x for x in cc if x[0] == t) for t in (0, 1)], key=len)
        assert len(small) <= 18
        plans = []
        for mask in range(1 << len(small)):
            free = {v for j, v in enumerate(small) if (mask >> j) & 1}
            need = set().union(*(edges[v] for v in free))
            picked = set(small) - free
            if all(edges[x] - need for x in picked):
                cover = picked | need
                a = sum(v[0] == 0 for v in cover)
                plans.append(((a, len(cover) - a), cover))
        assert plans
        yield plans


def dp(parts):
    steps = [{(0, 0): []}]
    for options in parts:
        row = defaultdict(list)
        for x, y in steps[-1]:
            for (a, b), data in options:
                row[x + a, y + b].append(((x, y), data))
        # only Pareto corner costs are needed
        frontier = {}
        last = float("inf")
        for x, y in sorted(row):
            if y < last:
                last = y
                frontier[x, y] = row[x, y]
        steps.append(frontier)
    return steps


def price(order, obs):
    routes = set(zip(order, order[1:]))
    return [len({k for e, k in a.items() if e not in routes}) for a in obs]


def read(path):
    for r in csv.DictReader(open(path), delimiter="\t"):
        yield (
            r["id"],
            *[list(map(int, r[x].split(","))) for x in ("widths", "alternate", "row")],
        )
