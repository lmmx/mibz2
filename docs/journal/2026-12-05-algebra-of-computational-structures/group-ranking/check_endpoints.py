#!/usr/bin/env python3
"""Finite checks for route-free weighted path assembly and packed code chunks.

This is a mathematical checker, not a decoder implementation or a timing model.
Its Python objects, lists, assertions and oracle traversals are not charged as
an implementation. The construction itself sees only unordered permutation
edges, their positive word lengths, and a fixed cut set. Oracle walks are used
only after construction to check order and weighted positions.
"""

from __future__ import annotations

from dataclasses import dataclass, field
from itertools import permutations
import json
import random


@dataclass
class Chunk:
    capacity: int
    slots: list[int] = field(init=False)
    lo: int = 0
    count: int = 0
    weight: int = 0
    prev: "Chunk | None" = None
    next: "Chunk | None" = None

    def __post_init__(self):
        self.slots = [-1] * self.capacity

    def values(self):
        return [self.slots[(self.lo + i) % self.capacity] for i in range(self.count)]

    def append(self, code):
        assert self.count < self.capacity
        self.slots[(self.lo + self.count) % self.capacity] = code
        self.count += 1

    def prepend(self, code):
        assert self.count < self.capacity
        self.lo = (self.lo - 1) % self.capacity
        self.slots[self.lo] = code
        self.count += 1


@dataclass
class Component:
    head: int
    tail: int
    first: Chunk
    last: Chunk
    weight: int


class Assembly:
    def __init__(self, p, order, cuts, lengths, capacity):
        n = len(p)
        assert sorted(p) == list(range(n))
        assert sorted(order) == list(range(n))
        assert cuts and all(0 <= x < n for x in cuts)
        assert len(lengths) == n and min(lengths) > 0 and capacity >= 1
        self.n, self.cuts, self.capacity = n, sorted(cuts), capacity
        self.cut_dest = {c: n + i for i, c in enumerate(self.cuts)}
        self.partner = list(range(n + len(cuts)))
        self.component = [None] * (n + len(cuts))
        self.lengths = lengths
        self.moves = [0] * n
        self.live_chunks = self.peak_chunks = self.allocations = self.merges = 0
        self.births = self.unary = self.binary = 0
        self.closed = []
        self.self_closed = 0
        self.events = []
        for code, source in enumerate(order):
            dest = self.cut_dest.get(p[source], p[source])
            self.events.append((source, dest, code))
            self.insert(source, dest, code)

    def new_chunk(self, code):
        c = Chunk(self.capacity)
        c.append(code)
        c.weight = self.lengths[code]
        self.live_chunks += 1
        self.allocations += 1
        self.peak_chunks = max(self.peak_chunks, self.live_chunks)
        return c

    def insert(self, u, v, code):
        # Exactly two partner lookups; queried vertices are exposed endpoints.
        a, b = self.partner[u], self.partner[v]
        left, right = self.component[u], self.component[v]
        if left is not None:
            assert left.tail == u and left.head == a
        else:
            assert a == u
        if right is not None:
            assert right.head == v and right.tail == b
        else:
            assert b == v
        # A newly closed uncut cycle cannot contain any marked/cut vertex.
        closing = (left is not None and left is right) or u == v
        if closing:
            assert a == v and b == u and a < self.n and b < self.n
            self.self_closed += left is None
            right = None
        weight = self.lengths[code]
        if left is not None:
            first, last = left.first, left.last
            if last.count < self.capacity:
                last.append(code)
                last.weight += weight
            else:
                c = self.new_chunk(code)
                last.next, c.prev = c, last
                last = c
            if right is not None:
                self.binary += 1
                x, y = last, right.first
                last = right.last
                if x.count + y.count <= self.capacity:
                    self.merges += 1
                    self.live_chunks -= 1
                    if x.count <= y.count:
                        # Copy the smaller left chunk into the right chunk.
                        vals = x.values()
                        for z in reversed(vals):
                            self.moves[z] += 1
                            y.prepend(z)
                        y.weight += x.weight
                        y.prev = x.prev
                        if x.prev is not None:
                            x.prev.next = y
                        else:
                            first = y
                    else:
                        # Copy the smaller right chunk into the left chunk.
                        vals = y.values()
                        for z in vals:
                            self.moves[z] += 1
                            x.append(z)
                        x.weight += y.weight
                        x.next = y.next
                        if y.next is not None:
                            y.next.prev = x
                        else:
                            last = x
                else:
                    x.next, y.prev = y, x
            elif not closing:
                self.unary += 1
        elif right is not None:
            self.unary += 1
            first, last = right.first, right.last
            if first.count < self.capacity:
                first.prepend(code)
                first.weight += weight
            else:
                c = self.new_chunk(code)
                c.next, first.prev = first, c
                first = c
        else:
            self.births += 1
            first = last = self.new_chunk(code)
        total = weight + (left.weight if left else 0) + (right.weight if right else 0)
        if closing:
            # No later event can touch this closed component: all its incoming
            # and outgoing edges have arrived. A decoder can retire it directly.
            self.closed.append(Component(a, b, first, last, total))
            return
        comp = Component(a, b, first, last, total)
        # Exactly two partner writes. Interior stale entries are never queried.
        self.partner[a] = b
        self.partner[b] = a
        self.component[a] = comp
        self.component[b] = comp


def cycles(p):
    remaining = set(range(len(p)))
    out = []
    while remaining:
        c, x = [], min(remaining)
        while x in remaining:
            c.append(x)
            remaining.remove(x)
            x = p[x]
        out.append(c)
    return out


def check(p, order, cuts, lengths, capacity):
    built = Assembly(p, order, cuts, lengths, capacity)
    time = {source: t for t, source in enumerate(order)}
    chunk_count = adjacent = visited = output_length = 0
    all_codes = []
    path_roots = [(start, built.component[start], False) for start in sorted(cuts)]
    path_roots.extend((comp.head, comp, True) for comp in built.closed)
    for start, comp, closed in path_roots:
        # Oracle only: the constructor above never sees this walk.
        expect, row = [], start
        while True:
            expect.append(time[row])
            row = p[row]
            if row in cuts or (closed and row == start):
                break
        assert comp is not None and comp.head == start
        if closed:
            assert row == start and all(order[z] not in cuts for z in expect)
        else:
            assert comp.tail == built.cut_dest[row]
            assert built.component[comp.tail] is comp
            assert built.partner[start] == comp.tail
        got, offsets, cursor, chunk = [], [], 0, comp.first
        seen_chunks = set()
        while chunk is not None:
            assert id(chunk) not in seen_chunks
            seen_chunks.add(id(chunk))
            values = chunk.values()
            assert 0 < len(values) <= capacity
            assert chunk.weight == sum(lengths[z] for z in values)
            if chunk.prev is not None:
                assert chunk.prev.next is chunk
                assert chunk.prev.count + chunk.count > capacity
            if chunk.next is not None:
                assert chunk.next.prev is chunk
            local = 0
            for z in values:
                offsets.append(cursor + local)
                local += lengths[z]
            assert local == chunk.weight
            cursor += chunk.weight
            got.extend(values)
            chunk_count += 1
            if chunk.next is None:
                assert comp.last is chunk
            chunk = chunk.next
        expected_offsets, off = [], 0
        for z in expect:
            expected_offsets.append(off)
            off += lengths[z]
        assert got == expect
        assert offsets == expected_offsets and cursor == off == comp.weight
        output_length += off
        visited += len(expect)
        all_codes.extend(got)
        adjacent += sum(abs(a - b) == 1 for a, b in zip(expect, expect[1:]))
        if closed and len(expect) > 1:
            adjacent += abs(expect[-1] - expect[0]) == 1
    assert visited == len(p) and sorted(all_codes) == list(range(len(p)))
    assert output_length == sum(lengths)
    assert chunk_count == built.live_chunks
    assert built.births - built.binary == len(cuts) + len(built.closed)
    assert built.births + built.unary + built.binary + len(built.closed) - built.self_closed == len(
        p
    )
    assert capacity * (chunk_count - len(cuts) - len(built.closed)) < 2 * len(p)
    assert max(built.moves) <= capacity.bit_length() - 1

    # Independent native-event test for the exact implicit +/-1-span count.
    native_adjacent = 0
    direction = 0
    span_count = 0
    previous = None
    for source in order:
        if previous is None:
            span_count += 1
        else:
            forward = p[previous] == source and source not in cuts
            reverse = p[source] == previous and previous not in cuts
            # A 2-cycle not hit by cuts has both cyclic adjacencies. A single
            # +/-1 interval can represent it after choosing either seam.
            if forward and reverse:
                adjacent -= 1
                reverse = False
            d = 1 if forward else -1 if reverse else 0
            if d:
                native_adjacent += 1
                assert direction in (0, d)
                direction = d
            else:
                span_count += 1
                direction = 0
        previous = source
    assert native_adjacent == adjacent
    assert span_count == len(p) - adjacent
    return sum(built.moves), chunk_count, span_count


def main():
    totals = dict(
        cases=0,
        moved_members=0,
        final_chunks=0,
        implicit_spans=0,
        max_n=0,
        random_cases=0,
        failures=0,
    )

    def run(p, order, cuts, lengths, capacity):
        moved, chunks, spans = check(p, order, cuts, lengths, capacity)
        totals["cases"] += 1
        totals["moved_members"] += moved
        totals["final_chunks"] += chunks
        totals["implicit_spans"] += spans
        totals["max_n"] = max(totals["max_n"], len(p))

    # Every permutation, event order and nonempty cut set through n=4, including
    # unmarked cycles closed online and then retired.
    for n in range(1, 5):
        for p in permutations(range(n)):
            cyc = cycles(p)
            for mask in range(1, 1 << n):
                cuts = {i for i in range(n) if mask & (1 << i)}
                for order in permutations(range(n)):
                    for capacity in (1, 2, 3, 4, 16, 32, 64):
                        # Lengths are deliberately unequal and include long words.
                        lengths = [1 + ((t * 11 + p[order[t]] * 7) % 37) for t in range(n)]
                        run(p, order, cuts, lengths, capacity)
    # All n=5 permutations/event orders with canonical cuts, nonuniform lengths.
    n = 5
    for p in permutations(range(n)):
        cuts = {min(c) for c in cycles(p)}
        for order in permutations(range(n)):
            lengths = [1 + (17 * t + order[t]) % 73 for t in range(n)]
            for capacity in (2, 3, 32):
                run(p, order, cuts, lengths, capacity)
    # Larger deterministic permutations exercise ring wrap and repeated merging.
    rng = random.Random(20261207)
    for _ in range(1000):
        n = rng.randrange(6, 201)
        p, order = list(range(n)), list(range(n))
        rng.shuffle(p)
        rng.shuffle(order)
        cuts = {min(c) for c in cycles(p)}
        cuts.update(x for x in range(n) if rng.randrange(16) == 0)
        lengths = [rng.randrange(1, 4097) for _ in range(n)]
        for capacity in (1, 2, 3, 16, 32, 64):
            run(p, order, cuts, lengths, capacity)
            totals["random_cases"] += 1
    print(json.dumps(totals, sort_keys=True, indent=2))


if __name__ == "__main__":
    main()
