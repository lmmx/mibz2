#!/usr/bin/env python3
"""Reference for selective Phi placement from run records and a primary rank.

Only 'oracle' and 'tests' expand the original row permutation. The constructor
uses rank predecessor queries, sorted deleted coordinates and a weighted
two-list contraction. List indexing here prioritises clarity over speed.
"""

from bisect import bisect_left, bisect_right
from itertools import groupby, product
import json


def runs(col):
    return [(ch, len(list(xs))) for ch, xs in groupby(col)]


def charts(records):
    end = 0
    by_symbol = {}
    for ch, width in records:
        by_symbol.setdefault(ch, []).append((end, width))
        end += width
    base = 0
    strips = []
    for ch in sorted(by_symbol):
        for target, width in by_symbol[ch]:
            strips.append((base, target, width, ch))
            base += width
    return end, strips


def contract(pieces, keep):
    """Weighted cycle given by (domain, image, width, weight) strips.

    Isolate requested rows on the domain side. Store total duration, first
    and last mark with their offsets. Each nonempty mark list has width one.
    Output only the marked successor graph and the number of tail moves.
    """
    cuts = sorted(keep)
    bands = []
    for d, b, w, t in pieces:
        last = d
        for i in range(bisect_left(cuts, d), bisect_left(cuts, d + w)):
            p = cuts[i]
            if p > last:
                bands.append((last, b + last - d, p - last, (t, None, None)))
            mark = (p, 0)
            bands.append((p, b + p - d, 1, (t, mark, mark)))
            last = p + 1
        if last < d + w:
            bands.append((last, b + last - d, d + w - last, (t, None, None)))
    top = sorted(range(len(bands)), key=lambda i: bands[i][0])
    bot = sorted(top, key=lambda i: bands[i][1])
    size = [b[2] for b in bands]
    label = [b[3] for b in bands]
    succ = {}

    def link(last, first, elapsed):
        assert last[0] not in succ
        succ[last[0]] = (first[0], elapsed - last[1] + first[1])

    def add(left, right):
        a, f, l = left
        b, g, h = right
        if l and g:
            link(l, g, a)
        return (a + b, f or (g and (g[0], g[1] + a)), (h and (h[0], h[1] + a)) or l)

    steps = 0
    while len(top) > 1:
        steps += 1
        x, y = top[-1], bot[-1]
        assert x != y
        a, b = size[x], size[y]
        z = add(label[y], label[x])
        if a > b:
            assert label[x][1] is None
            size[x] -= b
            label[y] = z
            bot.pop()
            bot.insert(bot.index(x) + 1, y)
        elif b > a:
            assert label[y][1] is None
            size[y] -= a
            label[x] = z
            top.pop()
            top.insert(top.index(y) + 1, x)
        else:
            label[x] = z
            bot.pop()
            top.pop()
            top[top.index(y)] = x
    t, f, l = label[top[0]]
    assert size[top[0]] == 1
    link(l, f, t)
    assert set(succ) == set(keep)
    return succ, steps, len(bands)


def select(records, primary, B, detail=False):
    """Return (SA[y], SA[y-1], c, e, immediate next head, modular shift).

    B >= 2 selects gap chains of c >= B including the terminal row.
    SA of a discarded row is never tabulated. A requested discarded flank
    is located via a retained terminal and its offset on the skipped arc.
    """
    assert B >= 2
    n, bands = charts(records)
    to_head = {e: h for e, h, _, _ in bands}
    to_end = {h: e for e, h, _, _ in bands}
    heads = sorted(to_end)

    def lf(x):
        h = heads[bisect_right(heads, x) - 1]
        return to_end[h] + x - h

    removed = {}
    short = {}
    ends = []
    probes = 0
    for e in to_head:
        path = [e]
        while len(path) < B - 1 and path[-1] not in to_end:
            path.append(lf(path[-1]))
            probes += 1
        h = path[-1]
        if h in to_end:
            short[h] = (len(path), to_head[e])
            for offset, z in enumerate(reversed(path)):
                assert z not in removed
                removed[z] = (h, offset)
        else:
            ends.append(e)
    starts = set(to_end) - set(short)
    assert len(starts) == len(ends)
    if not starts:
        return {}, dict(short=len(short), probes=probes, steps=0)

    holes = sorted(removed)

    def rank(x):
        return x - bisect_left(holes, x)

    pieces = []
    for e, h, width, _ in bands:
        a = rank(e + width) - rank(e + 1)
        assert a == rank(h + width) - rank(h + 1)
        if a:
            pieces.append((rank(e + 1), rank(h + 1), a, 1))
    continuations = len(pieces)
    via = {}
    by_head = {}
    for e in ends:
        h = to_head[e]
        wait = 1
        while h in short:
            assert h not in via
            via[h] = (e, wait)
            c, h = short[h]
            wait += c
        by_head[h] = rank(e), wait
        pieces.append((rank(e), rank(h), 1, wait))
    assert set(via) == set(short)
    assert sum(w * dur for _, _, w, dur in pieces) == n

    def lift(x):
        if x in by_head:
            return by_head[x]
        if x not in removed:
            return rank(x), 0
        h, off = removed[x]
        e, dist = via[h]
        return rank(e), dist + off

    origin, displacement = lift(primary)

    def flank(h):
        z = h - 1
        if z in removed or z in by_head:
            return lift(z)
        # z is the last retained rank of its run. Isolate its incoming edge.
        return rank(lf(z)), 1  # LF of a run tail is already a strip endpoint.

    anchor = min(starts)
    marks = {rank(e) for e in ends} | {origin, flank(anchor)[0]}
    succ, steps, nbands = contract(pieces, marks)
    assert nbands <= len(pieces) + 3
    pos = {}
    cursor, at = origin, -displacement
    while cursor not in pos:
        pos[cursor] = at % n
        cursor, dist = succ[cursor]
        at += dist
    assert at + displacement == n and cursor == origin and set(pos) == marks

    def placed(x):
        mark, d = lift(x)
        return (pos[mark] + d) % n

    assert placed(primary) == 0
    by_end = {rank(e): e for e in ends}
    result = {}
    for h in sorted(starts):
        node, wait = by_head[h]
        node, dist = succ[node]
        c = 1 + dist - wait
        while node not in by_end:
            node, dist = succ[node]
            c += dist
        e = by_end[node]
        result[h] = (placed(h), c, e)

    # Recover all surviving left flanks from a single placed left flank.
    # A second independent reader would mark each requested flank instead.
    tail_next = {}
    for i, (e, _, _, _) in enumerate(bands):
        _, h, width, _ = bands[i - 1]
        tail_next[e] = (h + width) % n
    back = {h: e for e, h in to_head.items()}
    mark, offset = flank(anchor)
    src = (pos[mark] + offset) % n
    h = anchor
    for _ in range(len(starts)):
        q, c, e = result[h]
        result[h] = (q, src, c, e, to_head[e], (src - q) % n)
        duration = c
        h = tail_next[e]
        while h in short:
            c0, j = short[h]
            duration += c0
            h = tail_next[back[j]]
        src = (src + duration) % n
    assert h == anchor and src == (pos[mark] + offset) % n
    stats = dict(
        short=len(short),
        probes=probes,
        internal=continuations,
        marks=len(marks),
        pieces=len(pieces),
        refined=nbands,
        steps=steps,
    )
    if detail:
        stats.update(
            deleted_primary=primary in removed,
            packed=sorted(pieces),
            via=sorted(via.items()),
            origin=lift(primary),
            succ=sorted(succ.items()),
        )
    return result, stats


def oracle(col, primary):
    n = len(col)
    psi = sorted(range(n), key=col.__getitem__)
    sa = {}
    row = primary
    for i in range(n):
        if row in sa:
            return None
        sa[row] = i
        row = psi[row]
    assert row == primary
    H = {0} | {x for x in range(1, n) if col[x] != col[x - 1]}
    ans = {}
    for h in H:
        if not h:
            continue
        e = h
        while psi[e] not in H:
            e = psi[e]
        q, s = sa[h], sa[h - 1]
        ans[h] = q, s, (sa[psi[e]] - q) % n, e, psi[e], (s - q) % n
    return ans


def tests():
    cases = answers = primary_deleted = 0
    for sigma, size in [(2, 10), (3, 7)]:
        for n in range(2, size + 1):
            for col in product(range(sigma), repeat=n):
                if oracle(col, 0) is None:
                    continue
                for rho in range(n):
                    truth = oracle(col, rho)
                    for B in range(2, min(n, 6) + 1):
                        out, census = select(runs(col), rho, B, True)
                        assert out == {h: a for h, a in truth.items() if a[2] >= B}
                        cases += 1
                        answers += len(out)
                        primary_deleted += bool(out and census["deleted_primary"])
    print(
        json.dumps(
            dict(
                cases=cases,
                answers=answers,
                selected_with_deleted_primary=primary_deleted,
                example=select(runs("1010011100"), 0, 4, True),
            ),
            indent=2,
        )
    )


if __name__ == "__main__":
    tests()
