"""Whole-event repeat oracle for first-open tapes. Prices one event per copy.

Repeats may overlap their earlier source. Optional peepholes combine the same
baseline calls as the committed tape_overlay_census.py. Token names can be
raw rules, structurally interned rules, or ideal exact event-spelling IDs.
Reproduces the journal's 200k root-order experiments from raw files.
"""

import argparse
from collections import deque
from itertools import accumulate, product
from pathlib import Path

import numpy as np


def rle1(raw):
    out = bytearray()
    i = 0
    while i < len(raw):
        j = i + 1
        while j < len(raw) and raw[j] == raw[i] and j - i < 259:
            j += 1
        count = j - i
        if count >= 4:
            out.extend(bytes([raw[i]]) * 4)
            out.append(count - 4)
        else:
            out.extend(raw[i:j])
        i = j
    return bytes(out)


def cyclic_sa(t):
    n = len(t)
    ranks = np.frombuffer(t, np.uint8)
    jump = 1
    while True:
        following = np.roll(ranks, -jump)
        order = np.lexsort((following, ranks))
        a, b = ranks[order], following[order]
        changed = np.r_[True, (a[1:] != a[:-1]) | (b[1:] != b[:-1])]
        ranks = np.empty(n, dtype=np.int64)
        ranks[order] = np.cumsum(changed) - 1
        if ranks.max() == n - 1:
            return order
        if jump >= n:
            raise ValueError("expected a primitive block")
        jump *= 2


class BandList:
    def __init__(self, order):
        self.prev, self.next = [-1] * len(order), [-1] * len(order)
        for a, b in zip(order, order[1:]):
            self.next[a], self.prev[b] = b, a
        self.last = order[-1]

    def remove(self, band):
        left, right = self.prev[band], self.next[band]
        if left >= 0:
            self.next[left] = right
        if right >= 0:
            self.prev[right] = left
        else:
            self.last = left

    def insert_after(self, band, anchor):
        right = self.next[anchor]
        self.prev[band], self.next[band], self.next[anchor] = anchor, right, band
        if right >= 0:
            self.prev[right] = band
        else:
            self.last = band

    def replace(self, old, new):
        a, b = self.prev[old], self.next[old]
        self.prev[new], self.next[new] = a, b
        if a >= 0:
            self.next[a] = new
        if b >= 0:
            self.prev[b] = new
        else:
            self.last = new


def build(last):
    starts = np.r_[0, np.nonzero(last[1:] != last[:-1])[0] + 1]
    widths = np.diff(np.r_[starts, len(last)]).tolist()
    labels = last[starts].tolist()
    r = len(labels)
    bottom = BandList(list(range(r)))
    top = BandList(sorted(range(r), key=labels.__getitem__))
    word = list(range(r))
    rules = [None] * r
    sizes = [1] * r
    while top.last != bottom.last:
        a, z = top.last, bottom.last
        rule = len(rules)
        children = (word[z], word[a])
        sizes.append(sum(sizes[i] for i in children))
        rules.append(children)
        if widths[a] > widths[z]:
            widths[a] -= widths[z]
            word[z] = rule
            bottom.remove(z)
            bottom.insert_after(z, a)
        elif widths[a] < widths[z]:
            widths[z] -= widths[a]
            word[a] = rule
            top.remove(a)
            top.insert_after(a, z)
        else:
            top.remove(a)
            bottom.remove(z)
            bottom.replace(a, z)
            word[z] = rule
    root = word[top.last]
    assert sizes[root] == len(last)
    return rules, sizes, root, labels, starts


def expand(roots, labels, rules):
    data = bytearray()
    stack = list(reversed(roots))
    while stack:
        v = stack.pop()
        if rules[v] is None:
            data.append(labels[v])
        else:
            a, b = rules[v]
            stack.extend([b, a])
    return bytes(data)


def suffix_order(symbols):
    rank = np.asarray(symbols, dtype=np.int64)
    n = len(rank)
    step = 1
    while n:
        other = np.full(n, -1, dtype=np.int64)
        if step < n:
            other[: n - step] = rank[step:]
        order = np.lexsort((other, rank))
        a, b = rank[order], other[order]
        boundaries = (a[1:] != a[:-1]) | (b[1:] != b[:-1])
        if boundaries.all():
            return order.tolist()
        rank = np.empty(n, dtype=np.int64)
        rank[order] = np.cumsum(np.r_[0, boundaries])
        step *= 2
    return []


def longest_previous_factors(symbols, with_sources=False):
    n = len(symbols)
    sa = suffix_order(symbols)
    rank = [0] * n
    for x, p in enumerate(sa):
        rank[p] = x
    h = 0
    lcp = [0] * (n + 1)
    for p, x in enumerate(rank):
        if x == 0:
            h = 0
            continue
        q = sa[x - 1]
        while p + h < n and q + h < n and symbols[p + h] == symbols[q + h]:
            h += 1
        lcp[x] = h
        h = max(0, h - 1)
    left = list(range(-1, n))
    right = list(range(1, n + 1))
    extent = [0] * n
    sources = [-1] * n
    for p in reversed(range(n)):
        x = rank[p]
        i, j = left[x], right[x]
        extent[p] = max(lcp[x], lcp[j])
        if extent[p] > 0:
            sources[p] = sa[i] if lcp[x] >= lcp[j] else sa[j]
        lcp[j] = min(lcp[x], lcp[j])
        left[j] = i
        if i >= 0:
            right[i] = j
    return (extent, sources) if with_sources else extent


def min_events(widths, extent, threshold, run_starts, return_plan=False):
    n = len(widths)
    offsets = [0, *accumulate(widths)]
    best = [0] * (n + 1)
    choices = deque()
    insert = 0
    previous = [None] * (n + 1) if return_plan else None
    for j in range(1, n + 1):
        while insert < j and offsets[insert] + threshold <= offsets[j]:
            while choices and best[choices[-1]] >= best[insert]:
                choices.pop()
            choices.append(insert)
            insert += 1
        while choices and choices[0] + extent[choices[0]] < j:
            choices.popleft()
        if run_starts[j - 1] == j - 1 or best[j - 1] < best[base]:
            base = j - 1
        start, overlay = base, False
        if choices and best[choices[0]] < best[base]:
            start, overlay = choices[0], True
        best[j] = best[start] + 1
        if return_plan:
            previous[j] = (start, overlay)

    if not return_plan:
        return best[n]
    plan = []
    end = n
    while end:
        start, overlay = previous[end]
        plan.append((start, end, overlay))
        end = start
    return list(reversed(plan))


def brute(symbols, w, L, runs):
    n = len(w)
    cost = [0] + [n + 1] * n
    max_match = []
    for i in range(n):
        M = 0
        for p in range(i):
            match = 0
            while i + match < n and symbols[i + match] == symbols[p + match]:
                match += 1
            M = max(match, M)
        max_match.append(M)
        for j in range(i + 1, n + 1):
            if (j - i <= M and sum(w[i:j]) >= L) or runs[j - 1] <= i:
                cost[j] = min(cost[j], 1 + cost[i])
    return max_match, cost[-1]


def test():
    cases = 0
    for n in range(1, 10):
        for symbols in product(range(2), repeat=n):
            width = [2 + x for x in symbols]
            lpf = longest_previous_factors(symbols)
            for pipe in (1, 2, 3):
                runs = [i - i % pipe for i in range(n)]
                for L in (1, 3, 5, 7):
                    ref, cost = brute(symbols, width, L, runs)
                    assert ref == lpf and min_events(width, lpf, L, runs) == cost
                    cases += 1
    print(f"{cases:,} brute-force LPF/weighted threshold planner comparisons passed")


def replay(plan, widths, events, sources, root_text):
    offsets = [0, *accumulate(widths)]
    result = bytearray()
    for start, end, overlay in plan:
        dest, stop = offsets[start], offsets[end]
        assert len(result) == dest
        if overlay:
            source = offsets[sources[start]]
        else:
            delta = events[start][1]
            if delta is None:
                # A fallback literal run carries its raw byte immediates.
                result.extend(root_text[dest:stop])
                continue
            source = dest + delta
        assert 0 <= source < dest
        for offset in range(stop - dest):
            result.append(result[source + offset])
    assert result == root_text


def census(path):
    raw = Path(path).read_bytes()[:200000]
    encoded = rle1(raw)
    bwt = np.frombuffer(encoded, dtype=np.uint8)[(cyclic_sa(encoded) - 1) % len(encoded)]
    rules, sizes, root, labels, _ = build(bwt)
    text = expand([root], labels, rules)
    first = {}
    events = []
    p = 0
    tasks = [root]
    while tasks:
        v = tasks.pop()
        if v in first:
            events.append((v, first[v] - p))
        else:
            first[v] = p
            if rules[v] is not None:
                a, b = rules[v]
                tasks += [b, a]
                continue
            events.append((v, None))
        p += sizes[v]
    assert p == len(text)
    structural = []
    interner = {}
    for i, children in enumerate(rules):
        key = labels[i] if children is None else tuple(structural[v] for v in children)
        structural.append(interner.setdefault(key, len(interner)))
    raw_ids = [v for v, _ in events]
    widths = [sizes[v] for v in raw_ids]
    byte_table = {}
    spelling = []
    offsets = [0, *accumulate(widths)]
    for a, b in zip(offsets, offsets[1:]):
        key = text[a:b]
        spelling.append(byte_table.setdefault(key, len(byte_table)))
    peephole = []
    for i, (_, delta) in enumerate(events):
        peephole.append(i if i == 0 or delta != events[i - 1][1] else peephole[-1])
    print(path, "events", len(events), "peepholed", len(set(peephole)))
    for name, ids in (
        ("raw", raw_ids),
        ("struct", [structural[v] for v in raw_ids]),
        ("bytes", spelling),
    ):
        lpf, sources = longest_previous_factors(ids, with_sources=True)
        for L in (8, 16):
            line = []
            for run_starts in (range(len(events)), peephole):
                plan = min_events(widths, lpf, L, run_starts, return_plan=True)
                replay(plan, widths, events, sources, text)
                line.append(len(plan))
            print(
                name,
                L,
                "raw/peepholed costs",
                *line,
                "fractions",
                *(round(x / len(events), 4) for x in line),
            )


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__)
    a.add_argument("--test", action="store_true")
    a.add_argument("paths", nargs="*")
    args = a.parse_args()
    if args.test:
        test()
    for p in args.paths:
        census(p)
