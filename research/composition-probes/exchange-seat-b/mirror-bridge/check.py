"""A triangular c-to-a bridge bound and a matching family on primitive columns."""

from collections import Counter, deque
from itertools import groupby, product
from math import isqrt
from pathlib import Path
from runpy import run_path

PROBES = Path(__file__).resolve().parents[2]
UPSTREAM = run_path(str(PROBES / "ternary-bucket-reachability/check.py"))["prepare"]


class Column:
    def __init__(self, last):
        self.last = last
        self.n = len(last)
        self.a = last.count("a")
        self.b = last.count("b")
        self.c0 = self.a + self.b
        self.first = "".join(sorted(last))
        self.records = [None] * self.n
        self.counts = Counter()
        cursor = {"a": 0, "b": self.a, "c": self.c0}
        start = 0
        for char, items in groupby(last):
            length = sum(1 for _ in items)
            lo = cursor[char]
            hi = lo + length
            self.records[lo:hi] = [(lo, hi, start)] * length
            cursor[char] = hi
            self.counts[char] += 1
            start += length

    def primitive(self):
        psi = sorted(range(self.n), key=self.last.__getitem__)
        count = 1
        rank = psi[0]
        while rank:
            rank = psi[rank]
            count += 1
        return count == self.n

    def successor(self, rec):
        lo, hi, _ = rec
        return hi if hi < self.n and self.first[hi] == self.first[lo] else self.first.index(self.first[lo])


class Reader:
    def __init__(self, oracle, primary):
        self.oracle = oracle
        self.eligible = {primary}
        self.paid = set()
        self.known = [None] * oracle.n

    def query(self, rank):
        assert rank in self.eligible
        rec = self.oracle.records[rank]
        if rec not in self.paid:
            self.paid.add(rec)
            lo, hi, start = rec
            self.known[start:start + hi - lo] = [self.oracle.first[rank]] * (hi - lo)
            self.eligible.update(range(start, start + hi - lo))
            self.eligible.add(self.oracle.successor(rec))
        return rec

    def enumerate(self, rank):
        char = self.oracle.first[rank]
        for _ in range(self.oracle.counts[char]):
            rank = self.oracle.successor(self.query(rank))

    def bridge(self):
        p = self.known.index("c")
        rank = p
        trace = []
        while rank >= self.oracle.a:
            rec = self.query(rank)
            trace.append((rank, rec))
            rank = rec[2]
        return rank, trace

    def finish_by_complement(self, letter):
        result = "".join(letter if x is None else x for x in self.known)
        assert result == self.oracle.last


def cheaper_route(column, primary):
    reader = Reader(column, primary)
    reader.enumerate(primary)
    rank = reader.known.index("c")
    for _ in range(max(0, column.counts["b"] - column.counts["a"])):
        if rank < column.a:
            break
        rank = reader.query(rank)[2]
    if rank < column.a:
        reader.enumerate(rank)
        reader.finish_by_complement("b")
    else:
        reader.enumerate(rank)
        reader.finish_by_complement("a")
    return len(reader.paid)


def direct_check(column, primary):
    reader = Reader(column, primary)
    reader.enumerate(primary)
    rank, trace = reader.bridge()
    assert len(trace) == len({rec for _, rec in trace})
    p = reader.known.index("c")
    a2 = column.last[p:].count("a")
    assert a2 >= 1
    for j, (x, rec) in enumerate(trace):
        assert x - rec[2] >= a2 + j
    d = len(trace)
    assert d <= 1 + (isqrt(1 + 8 * (p - column.a)) - 1) // 2
    reader.enumerate(rank)
    reader.finish_by_complement("b")
    assert len(reader.paid) == column.counts["a"] + column.counts["c"] + d
    assert cheaper_route(column, primary) == column.counts["c"] + min(
        column.counts["b"], column.counts["a"] + d
    )
    return d


def family(m):
    """Choose the left b-run widths by their action on the remaining a ranks."""
    assert m >= 2
    low = []
    for j in range(m):
        k = 2 * j + 1
        while k >= m:
            k = 2 * (k - m)
        low.append(k)
    assert sorted(low) == list(range(m))
    inverse = {k: j for j, k in enumerate(low)}
    active = list(range(2 * m))
    parts = []
    for i in range(m):
        target = m + inverse[(i + 1) % m]
        offset = active.index(target)
        parts.extend(("b" * (len(active) + offset), "a"))
        active = active[offset + 1:] + active[:offset]
    offset = active.index(0)
    assert active[offset:] + active[:offset] == list(range(m))
    parts.extend(("b" * (m + offset), "c" * m, "a" * m, "cb" * m))
    return "".join(parts)


def shortest_bridge(column):
    """Give every c offer at time zero; BFS over b records before any a rank."""
    c_targets = (i for i, char in enumerate(column.last) if char == "c")
    queue = deque((column.records[i], 1) for i in c_targets if i < column.c0)
    visited = set()
    while queue:
        rec, cost = queue.popleft()
        if rec in visited:
            continue
        visited.add(rec)
        lo, hi, start = rec
        if start < column.a:
            return cost
        targets = {column.records[column.successor(rec)]}
        targets.update(column.records[q] for q in range(start, min(start + hi - lo, column.c0)))
        queue.extend((target, cost + 1) for target in targets if target not in visited)
    raise AssertionError("no b-to-a route")


def reconstruct_family(column, primary):
    reader = Reader(column, primary)
    reader.enumerate(primary)
    p = reader.known.index("c")
    _, trace = reader.bridge()
    # The observed domains cover the initial b occurrences up to the run ending at p.
    first_b = column.a
    for lo, hi, start in sorted(rec for _, rec in trace):
        assert lo == first_b
        first_b = hi
    lo, hi, start = trace[0][1]
    assert start + hi - lo == p
    for i in range(p):
        if reader.known[i] is None:
            reader.known[i] = "a"
    prefix_runs = sum(char == "a" for char, _ in groupby(reader.known[:p]))
    assert column.counts["a"] - prefix_runs == 1
    remaining = column.a - reader.known.count("a")
    candidates = []
    start = 0
    for char, group in groupby(reader.known):
        length = sum(1 for _ in group)
        if char is None:
            candidates.extend(range(start, start + length - remaining + 1))
        start += length
    choice, = candidates
    reader.known[choice:choice + remaining] = ["a"] * remaining
    reader.finish_by_complement("b")
    return len(reader.paid)


def main():
    print(" n  primitive columns  c-primary traces  worst b descent")
    for n in range(3, 12):
        columns = traces = worst = 0
        for chars in product("abc", repeat=n):
            last = "".join(chars)
            if last[0] != "b" or len(set(chars)) != 3 or last.index("c") < last.count("a"):
                continue
            c = Column(last)
            if c.counts["b"] < max(c.counts.values()) or not c.primitive():
                continue
            columns += 1
            for q in range(c.c0, n):
                worst = max(worst, direct_check(c, q))
                traces += 1
        print(f"{n:2} {columns:18} {traces:17} {worst:16}")

    print("m   rows   ka/kb/kc    shortest b bridge    pure calls    inferred calls")
    for m in (2, 3, 4, 5, 8, 16, 32, 64, 128):
        c = Column(family(m))
        assert c.primitive() and tuple(c.counts[ch] for ch in "abc") == (m + 1, 2 * m + 1, m + 1)
        if m <= 5:
            assert c.records == UPSTREAM(c.last)[1]
        assert shortest_bridge(c) == m + 1
        primaries = range(c.c0, c.n) if m <= 16 else (c.c0, c.n - 1)
        for q in primaries:
            assert direct_check(c, q) == m + 1
            assert reconstruct_family(c, q) == 2 * m + 2
        print(f"{m:3} {c.n:6} {m+1:3}/{2*m+1}/{m+1:<3} {m+1:18} {3*m+3:13} {2*m+2:17}")

    c = Column("babcaa")
    assert c.primitive() and c.records == UPSTREAM(c.last)[1]
    reader = Reader(c, c.c0)
    reader.enumerate(c.c0)
    _, trace = reader.bridge()
    lo, hi, start = trace[0][1]
    assert (c.last.index("c"), start, start + hi - lo) == (3, 0, 1)
    assert reader.known[2] is None and c.last[2] == "b"
    print(f"babcaa: first c at {c.last.index('c')}, paid b target [{start},{start + hi - lo}), "
          "another b at position 2.")


if __name__ == "__main__":
    main()
