"""Price whole-event ordinary copies and replay optimal plans. See --help."""

from __future__ import annotations

import argparse
from bisect import bisect_left
from collections import deque
from itertools import accumulate, product
from pathlib import Path

from token_repeats_census import suffix_order, rle1, cyclic_sa, build, expand
from w16_proxy_overlay_check import marked_grammar
import numpy as np


def ordinary_lpf(tokens):
    """Longest earlier nonoverlapping match in event units and a source for each."""
    n = len(tokens)
    sa = suffix_order(tokens)
    rank = [0] * n
    for k, i in enumerate(sa):
        rank[i] = k
    lcp = [0] * n
    h = 0
    for i, k in enumerate(rank):
        if k == 0:
            h = 0
            continue
        j = sa[k - 1]
        while i + h < n and j + h < n and tokens[i + h] == tokens[j + h]:
            h += 1
        lcp[k] = h
        h = max(0, h - 1)
    # Compressed trie of suffixes. A leaf can have the same depth as its parent
    # if the suffix ends exactly at a branch. All weights are in event units.
    depth, first, parent = [0], [n], [0]
    stack = [0]
    leaf = [0] * n
    for k, pos in enumerate(sa):
        while depth[stack[-1]] > lcp[k]:
            last = stack.pop()
        if depth[stack[-1]] < lcp[k]:
            node = len(depth)
            parent[last] = node
            depth.append(lcp[k])
            first.append(first[last])
            parent.append(stack[-1])
            stack.append(node)
        node = len(depth)
        leaf[pos] = node
        depth.append(n - pos)
        first.append(pos)
        parent.append(stack[-1])
        stack.append(node)
    # Parents can be created after children. Aggregate minima bottom-up.
    todo = [0] * len(depth)
    for v in range(1, len(depth)):
        todo[parent[v]] += 1
    ready = [v for v in range(1, len(depth)) if todo[v] == 0]
    while ready:
        v = ready.pop()
        p = parent[v]
        first[p] = min(first[p], first[v])
        todo[p] -= 1
        if p and todo[p] == 0:
            ready.append(p)
    jumps = [parent]
    for _ in range(len(depth).bit_length() - 1):
        prev = jumps[-1]
        jumps.append([prev[v] for v in prev])
    extent, source = [], []
    for i, v in enumerate(leaf):
        if first[v] + depth[v] <= i:
            extent.append(depth[v])
            source.append(first[v])
            continue
        # Find the highest infeasible node on the path from the leaf.
        for anc in reversed(jumps):
            p = anc[v]
            if first[p] + depth[p] > i:
                v = p
        p = parent[v]
        if i - first[v] > depth[p]:
            extent.append(i - first[v])
            source.append(first[v])
        else:
            extent.append(depth[p])
            source.append(first[p])
    return extent, source


def min_plan(widths, extent, source, disps, threshold, pack_literals):
    """Earliest-output vs repeated-event and baseline choices, with backtracking."""
    off = [0, *accumulate(widths)]
    n = len(widths)
    best, prev = [0] * (n + 1), [None] * (n + 1)
    active, base = deque(), deque()
    enter = group = 0
    for j in range(1, n + 1):
        while enter < j and off[j] - off[enter] >= threshold:
            while active and best[enter] <= best[active[-1]]:
                active.pop()
            active.append(enter)
            enter += 1
        while active and active[0] + extent[active[0]] < j:
            active.popleft()
        i = j - 1
        delta = disps[i]
        if i == 0 or disps[i - 1] != delta or (delta is None and not pack_literals):
            group = i
            base.clear()
        while base and best[i] <= best[base[-1]]:
            base.pop()
        base.append(i)
        low = group if delta is None else bisect_left(off, off[j] - delta, group, i + 1)
        while base and base[0] < low:
            base.popleft()
        assert base
        start = base[0]
        src = None if delta is None else off[start] - delta
        if active and best[active[0]] < best[start]:
            start = active[0]
            src = off[source[start]]
        best[j] = best[start] + 1
        prev[j] = (start, src)
    plan = []
    j = n
    while j:
        i, src = prev[j]
        plan.append((off[i], off[j], src))
        j = i
    return plan[::-1]


def census(path):
    t = rle1(Path(path).read_bytes()[:200000])
    r, roots, rules, sizes, labels, _ = marked_grammar(t)
    w16 = (roots, rules, sizes, labels)
    last = np.frombuffer(t, np.uint8)[(cyclic_sa(t) - 1) % len(t)]
    rules, sizes, root, labels, _ = build(last)
    for model, (roots, rules, sizes, labels) in [
        ("unbundled", ([root], rules, sizes, labels)),
        ("W16", w16),
    ]:
        encoded = expand(roots, labels, rules)
        if model == "W16":
            assert encoded == t
        cap = 16 if model == "W16" else 0
        seen, ids, widths, disps = {}, [], [], []
        stack = roots[::-1]
        pos = 0
        while stack:
            v = stack.pop()
            delta = None
            if sizes[v] > cap:
                if v in seen:
                    delta = pos - seen[v]
                else:
                    seen[v] = pos
                    if rules[v] is not None:
                        a, b = rules[v]
                        stack.extend((b, a))
                        continue
            ids.append(v)
            widths.append(sizes[v])
            disps.append(delta)
            pos += sizes[v]
        norm, table, packed = [], {}, []
        for v, ab in enumerate(rules):
            if ab is None:
                key = bytes([labels[v]])
            elif sizes[v] <= cap:
                a, b = ab
                key = packed[a] + packed[b]
            else:
                a, b = ab
                key = (norm[a], norm[b])
            packed.append(key if isinstance(key, bytes) else None)
            norm.append(table.setdefault(key, len(table)))
        extent, source = ordinary_lpf([norm[v] for v in ids])
        print(path, model, "t", len(ids), end=" ")
        for L in (8, 16):
            plan = min_plan(widths, extent, source, disps, L, model == "unbundled")
            out = bytearray()
            for a, b, src in plan:
                assert a == len(out)
                if src is None:
                    out.extend(encoded[a:b])  # packed arena / literal payload
                else:
                    assert 0 <= src <= a - (b - a)
                    out.extend(out[src : src + b - a])
            assert out == encoded
            print("L", L, "events", len(plan), end=" ")
        print(flush=True)


def tests():
    cases = 0
    for n in range(1, 11):
        for t in product(range(2), repeat=n):
            lens, sources = ordinary_lpf(t)
            for i in range(n):
                candidates = [0]
                for q in range(i):
                    h = 0
                    while i + h < n and q + h < i and t[i + h] == t[q + h]:
                        h += 1
                    candidates.append(h)
                assert lens[i] == max(candidates)
                if lens[i]:
                    assert sources[i] + lens[i] <= i
                    assert t[sources[i] : sources[i] + lens[i]] == t[i : i + lens[i]]
            cases += 1
    print(cases, "exhaustive ordinary extent / source checks")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--test", action="store_true")
    ap.add_argument("paths", nargs="*")
    a = ap.parse_args()
    if a.test:
        tests()
    for p in a.paths:
        census(p)
