#!/usr/bin/env python3
"""An integer bound on all disjoint assignments by pricing one worker path at a time."""

from collections import defaultdict


class Graph:
    """Retain only reached starts whose reward could still occur on this path."""

    def __init__(self, piece, allow, required=()):
        self.tail = {}
        self.child = defaultdict(list)
        for v, sources in allow.items():
            for u in sources:
                a = piece.root[u]
                assert a < v and self.tail.setdefault(a, u) == u
                self.child[a].append(v)
        self.start = sorted(self.tail.keys() - allow.keys())
        self.nodes = sorted([*self.start, *allow])
        self.gain = defaultdict(list)
        sources = defaultdict(int)
        self.only = defaultdict(int)
        self.exclude = defaultdict(int)
        for a, b, paid in required:
            sources[b] |= 1 << a
            if paid:
                self.only[b] |= 1 << a
            else:
                self.exclude[b] |= 1 << a
        for t in piece.terms:
            sources[t.end] |= 1 << t.start
            self.gain[t.end].append((1 << t.start, t.value))
        self.live = {}
        for a in reversed(self.nodes):
            mask = 0
            for v in self.child[a]:
                mask |= sources[v] | self.live[v]
            self.live[a] = mask

    def accepts(self, mask, v):
        """Branch on whether a particular earlier start is in the path to v."""
        return not (self.exclude[v] & mask) and (self.only[v] & mask) == self.only[v]

    def state(self, mask, v):
        """Forget old starts which cannot pay from here."""
        return (mask | (1 << v)) & self.live[v]

    def earns(self, mask, v):
        """Collect the pairs completed on arrival at v."""
        return sum(w for k, w in self.gain[v] if k & mask)

    def advance(self):
        """All reachable memory states in increasing topological order."""
        levels = defaultdict(set)
        for a in self.start:
            levels[a].add(self.state(0, a))
        for a in self.nodes:
            for v in self.child[a]:
                for mask in levels[a]:
                    if self.accepts(mask, v):
                        levels[v].add(self.state(mask, v))
        return levels


def upper(piece, allow, prices, mul, required=()):
    """Bound each path, then put back one integer price for each required node."""
    assert all(type(p) is int for p in prices)
    price = dict(zip(allow, prices, strict=True))
    g = Graph(piece, allow, required)
    levels = g.advance()
    best = {}
    for a in reversed(g.nodes):
        for mask in levels[a]:
            mx = 0
            for v in g.child[a]:
                if not g.accepts(mask, v):
                    continue
                gain = mul * g.earns(mask, v) - price[v]
                mx = max(mx, gain + best[v, g.state(mask, v)])
            best[a, mask] = mx
    return (sum(prices) + sum(best[a, g.state(0, a)] for a in g.start)) // mul
