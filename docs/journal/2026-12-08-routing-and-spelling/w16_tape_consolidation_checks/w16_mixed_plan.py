"""Minimum event counts on a W16 physical encoded tape under native-source coalescing.

Allows ordinary whole-token repeats and any subset of a supplied disjoint
k=1 overlay list. Either class can be disabled. All output copies are
disjoint from their destination. Replay checks the source of every copy.
"""

from bisect import bisect_left
from collections import deque
from itertools import accumulate
from pathlib import Path
import argparse

from ordinary_tape_plan import ordinary_lpf, marked_grammar, rle1
from token_repeats_census import suffix_order


def chart(t):
    sa = suffix_order(list(t))
    n = len(t)
    rank = [0] * n
    h = [0] * (n + 1)
    for r, i in enumerate(sa):
        rank[i] = r
    a = 0
    for i, r in enumerate(rank):
        if not r:
            a = 0
            continue
        j = sa[r - 1]
        while i + a < n and j + a < n and t[i + a] == t[j + a]:
            a += 1
        h[r] = a
        a = max(0, a - 1)
    for threshold in (8, 16):
        out = []
        i = 0
        while i < n:
            r = rank[i]
            opts = [
                (min(h[node], i - sa[k]), sa[k])
                for k, node in ((r - 1, r), (r + 1, r + 1))
                if 0 <= k < n and sa[k] < i
            ]
            width, q = max(opts, default=(0, 0))
            if width >= threshold:
                out.append((i, i + width, q))
                i += width
            else:
                i += 1
        yield threshold, out


def native(t):
    _, roots, rules, size, labels, marked = marked_grammar(t)
    addr = list(labels)
    # Arbitrary gap after the 256 literal addresses; only adjacency matters.
    where = 1024
    key, contents, seen = {}, [], []
    for v, ab in enumerate(rules):
        if ab is None:
            val = bytes([labels[v]])
        else:
            a, b = ab
            small = size[v] <= 16 and not marked[v]
            addr.append(where if small else None)
            if small:
                where += size[v]
            val = (contents[a] + contents[b]) if size[v] <= 16 else (seen[a], seen[b])
        contents.append(val if isinstance(val, bytes) else None)
        seen.append(key.setdefault(val, len(key)))
    st = roots[::-1]
    first = {}
    pos = 0
    events = []
    while st:
        v = st.pop()
        if size[v] <= 16:
            events.append((size[v], seen[v], "arena", addr[v] - pos))
        elif v in first:
            events.append((size[v], seen[v], "copy", first[v] - pos))
        else:
            first[v] = pos
            a, b = rules[v]
            st.extend((b, a))
            continue
        pos += size[v]
    assert pos == len(t)
    return events


def plan(t, events, L, intervals, extent, source, pack_literals=False):
    # Master coordinate list: a slot boundary or an endpoint of a proposed overlay.
    ends = [0, *accumulate(e[0] for e in events)]
    x = sorted(set(ends) | {v for a, b, _ in intervals for v in (a, b)})
    index = {p: i for i, p in enumerate(x)}
    at = {v: i for i, v in enumerate(ends)}
    chart_end = {b: (index[a], q) for a, b, q in intervals}
    d = [0] * len(x)
    back = [None] * len(x)
    copies, base = deque(), deque()
    g = e = enter = 0
    for j in range(1, len(x)):
        if x[j - 1] == ends[e + 1]:
            e += 1
            packed = pack_literals and events[e][2] == events[e - 1][2] == "arena"
            if not packed and events[e][2:] != events[e - 1][2:]:
                base.clear()
                g = j - 1
        kind, delta = events[e][2:]
        i = j - 1
        while base and d[base[-1]] >= d[i]:
            base.pop()
        base.append(i)
        low = g if kind == "arena" else bisect_left(x, x[j] + delta, g, i + 1)
        while base and base[0] < low:
            base.popleft()
        assert base
        origin = base[0]
        cost = d[origin] + 1
        move = (origin, None if kind == "arena" else x[origin] + delta, kind)
        if x[j] in chart_end:
            q, src = chart_end[x[j]]
            if d[q] + 1 < cost:
                cost, move = d[q] + 1, (q, src, "chart")
        if extent and x[j] in at:
            k = at[x[j]]
            while enter < k and ends[enter] + L <= ends[k]:
                prior = index[ends[enter]]
                while copies and d[index[ends[copies[-1]]]] >= d[prior]:
                    copies.pop()
                copies.append(enter)
                enter += 1
            while copies and copies[0] + extent[copies[0]] < k:
                copies.popleft()
            if copies:
                c = copies[0]
                q = index[ends[c]]
                if d[q] + 1 < cost:
                    cost, move = d[q] + 1, (q, ends[source[c]], "token")
        d[j], back[j] = cost, move
    j = len(x) - 1
    moves = []
    while j:
        i, src, kind = back[j]
        moves.append((x[i], x[j], src, kind))
        j = i
    out = bytearray()
    for a, b, src, kind in reversed(moves):
        assert a == len(out)
        if src is None:
            out.extend(t[a:b])  # reference oracle for arena content
        else:
            assert 0 <= src <= a - (b - a)
            out.extend(out[src : src + b - a])
    assert out == t
    return d[-1]


def check():
    """Compare the recurrence with an exhaustive edge graph on small tapes."""
    from random import Random

    rng = Random(84127)
    count = 0
    for _ in range(350):
        words = [b"a", b"ab", b"aaa", b"cb"]
        ids = [rng.randrange(len(words)) for _ in range(rng.randrange(2, 18))]
        off = [0, *accumulate(len(words[v]) for v in ids)]
        t = b"".join(words[v] for v in ids)
        events = []
        for i, v in enumerate(ids):
            earlier = [off[j] for j in range(i) if ids[j] == v]
            if earlier and rng.randrange(2):
                kind, src = "copy", rng.choice(earlier)
            else:
                kind, src = "arena", 3 * v
            events.append((len(words[v]), v, kind, src - off[i]))
        L = rng.randrange(1, 6)
        overlays = []
        a = 1
        while a < len(t):
            src = rng.randrange(a)
            m = 0
            while src + m < a and a + m < len(t) and t[src + m] == t[a + m]:
                m += 1
            if m >= L:
                m = rng.randint(L, m)
                overlays.append((a, a + m, src))
                a += m
            else:
                a += 1
        lens, sources = ordinary_lpf(ids)
        at = {x: i for i, x in enumerate(off)}
        for iv in ([], overlays):
            coords = sorted(set(off) | {x for a, b, _ in iv for x in (a, b)})
            candidates = {(a, b) for a, b, _ in iv}
            for packed in (False, True):
                for lpf in ([], lens):
                    naive = [0] + [len(t) + 1] * (len(coords) - 1)
                    for i, a in enumerate(coords[:-1]):
                        for j in range(i + 1, len(coords)):
                            b = coords[j]
                            touched = [
                                e[2:] for h, e in enumerate(events) if off[h] < b and off[h + 1] > a
                            ]
                            equal = all(k == touched[0] for k in touched)
                            legal = equal and (touched[0][0] == "arena" or b - a <= -touched[0][1])
                            legal |= packed and all(k == "arena" for k, _ in touched)
                            legal |= (a, b) in candidates
                            if lpf and a in at and b in at and b - a >= L:
                                x, y = at[a], at[b]
                                h = y - x
                                legal |= any(ids[p : p + h] == ids[x:y] for p in range(x - h + 1))
                            if legal:
                                naive[j] = min(naive[j], naive[i] + 1)
                    assert plan(t, events, L, iv, lpf, sources, packed) == naive[-1]
                    count += 1
    print(count, "direct comparisons of mixed-plan optimum")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--check", action="store_true")
    ap.add_argument("paths", nargs="*")
    args = ap.parse_args()
    if args.check:
        check()
    for path in args.paths:
        t = rle1(Path(path).read_bytes()[:200000])
        events = native(t)
        extent, source = ordinary_lpf([e[1] for e in events])
        print(path, "events", len(events))
        for L, over in chart(t):
            for packed in (False, True):
                result = [
                    plan(t, events, L, iv, ext, source, packed)
                    for iv, ext in (([], []), (over, []), ([], extent), (over, extent))
                ]
                print(
                    "L",
                    L,
                    "literal packing",
                    packed,
                    "baseline / optional chart / token / both:",
                    *result,
                    flush=True,
                )


if __name__ == "__main__":
    main()
