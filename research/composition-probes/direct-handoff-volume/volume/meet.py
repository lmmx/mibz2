#!/usr/bin/env python3
"""Evaluate an entry path by growing its prefix and suffix in either order."""

from collections import defaultdict

from chain import Graph


class Interior:
    """The exterior must remember only selected nodes still incident to the interior."""

    def __init__(self, piece, allow):
        self.g = Graph(piece, allow)
        self.end = 1 + max(self.g.nodes)
        self.after = defaultdict(int)
        self.before = defaultdict(int)
        self.prev = defaultdict(list)
        self.exit = {}
        self.neighbor = defaultdict(int)
        self.gain = defaultdict(list)
        for a in reversed(self.g.nodes):
            for v in self.g.child[a]:
                self.after[a] |= self.after[v] | (1 << v)
        for v in allow:
            for u in allow[v]:
                a = piece.root[u]
                if a in allow:
                    self.prev[v].append(a)
                    self.before[v] |= self.before[a] | (1 << a)
            self.prev[self.end].append(v)
            self.before[self.end] |= 1 << v
        for t in piece.terms:
            for a, b in ((t.start, t.end), (t.end, t.start)):
                self.neighbor[a] |= 1 << b
                self.gain[b].append((1 << a, t.value))
        for a in self.g.nodes:
            self.exit[a] = set(self.g.child[a]) | {self.end}
        self.info = {}

    def region(self, a, b):
        """A direct crossing stops. All remaining vertices can be reached from both sides."""
        key = (a, b)
        if key not in self.info:
            interior = self.after[a] & self.before[b]
            keep = 0
            mask = interior
            while mask:
                bit = mask & -mask
                keep |= self.neighbor[bit.bit_length() - 1]
                mask ^= bit
            front = tuple(v for v in self.g.child[a] if (1 << v) & interior)
            back = tuple(v for v in self.prev[b] if (1 << v) & interior)
            stop = b in self.exit[a]
            assert stop or (front and back)
            self.info[key] = (stop, front, back, keep)
        return self.info[key]

    def at(self, a, b, mask):
        """The two retained boundaries and the part of the outside that affects rewards."""
        return a, b, mask & self.region(a, b)[3]

    def entries(self):
        """One empty partial path for each possible worker supply."""
        return [self.at(a, self.end, 1 << a) for a in self.g.start]

    def extend(self, state, pivot):
        """One legal arc to the next job, or a direct connection across the gap."""
        a, b, mask = state
        stop, front, back, _ = self.region(a, b)
        if stop:
            yield None, None, None if b == self.end else (self.g.tail[a], b)
        left = a < pivot
        for v in front if left else back:
            add = mask | (1 << v)
            if left:
                yield v, self.at(v, b, add), (self.g.tail[a], v)
            else:
                yield v, self.at(a, v, add), None if b == self.end else (self.g.tail[v], b)


def count(g, pivot, limit):
    """Count reachable arcs up to a limit, without evaluating any prices."""
    todo = g.entries()
    seen = set(todo)
    n = 0
    while todo:
        state = todo.pop()
        for _, target, _ in g.extend(state, pivot):
            n += 1
            if n > limit:
                return n, len(seen)
            if target is not None and target not in seen:
                seen.add(target)
                todo.append(target)
    return n, len(seen)


def upper(piece, allow, prices, mul, pivot, required=(), pair_prices=()):
    """Recover the integer price bound via the two-boundary recurrence."""
    assert all(type(p) is int for p in prices)
    assert type(pivot) is int and all(type(p) is int for p in pair_prices)
    price = dict(zip(allow, prices, strict=True))
    g = Interior(piece, allow)
    credit = sum(prices)
    bonus = defaultdict(list)
    for (a, b, paid), p in zip(required, pair_prices, strict=True):
        if paid:
            credit += p
        bonus[a].append((1 << b, p))
        bonus[b].append((1 << a, p))
    cache = {}

    def value(state):
        if state not in cache:
            mask = state[2]

            def choices():
                for v, target, _ in g.extend(state, pivot):
                    if v is None:
                        yield 0
                    else:
                        w = sum(x for k, x in g.gain[v] if k & mask)
                        fee = sum(x for k, x in bonus[v] if k & mask)
                        yield mul * w - price[v] - fee + value(target)

            cache[state] = max(choices())
        return cache[state]

    return (credit + sum(map(value, g.entries()))) // mul
