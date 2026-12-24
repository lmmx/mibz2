#!/usr/bin/env python3
"""Gap-only elimination with two open ends. Python lists are a model.
A record's marks arrive on its rightmost lane. The primary can be on any lane.
No LF lap in the constructor. Only tests use the expanded oracle.
"""

from itertools import product
import json
from selective_phi import charts, oracle, runs


def paths(records, primary, selected=None):
    """Return a,b,c and optional primary location before any absolute SA.

    result[h] = (c, terminal, next_head)
    owner[x] = (head, offset) for requested x=(h-1)%n and primary.
    """
    n, bands = charts(records)
    end = {e: h for e, h, w, c in bands}
    heads = set(end.values())
    assert selected is None or set(selected) <= heads
    wanted = {(h - 1) % n for h in (selected if selected is not None else heads)}
    units = heads & set(end)
    result = {x: (1, x, end[x]) for x in units}
    owner = {x: (x, 0) for x in units if x in wanted or x == primary}
    # Each arrow stores a width, path duration, optional ports, and marks.
    # Explicit lists here are a slow oracle for a constant-time chain splice.
    dom, img, arrows = [], [], []

    def add(d, i, width, time, start=None, stop=None):
        id = len(arrows)
        marks = []
        if d is not None:
            dom.append((d, id))
        if i is not None:
            img.append((i, id))
            if i + width - 1 in wanted:
                marks.append((i + width - 1, width - 1, 0))
            if i <= primary < i + width and primary not in wanted:
                marks.append((primary, primary - i, 0))
        arrows.append((width, time, start, stop, marks))

    for e, h, w, _ in bands:
        if w > 1:
            add(e + 1, h + 1, w - 1, 1)
        if h not in units:
            add(None, h, 1, 1, start=h)
        if e not in units:
            add(e, None, 1, 0, stop=e)
    top = [j for _, j in sorted(dom)]
    bot = [j for _, j in sorted(img)]
    b, s = len(top) - len(heads) + len(units), len(heads) - len(units)
    ties = strict = phases = 0
    prev = None
    while top:
        x, y = top[-1], bot[-1]
        assert x != y
        a, u, _, stop, mx = arrows[x]
        d, v, start, _, my = arrows[y]
        take = min(a, d)

        # The selected suffix of each operand ends on its last lane.
        def split(w, dur, m, delta):
            left, moved = [], []
            for key, lane, t in m:
                assert lane == w - 1 or key == primary
                if lane < w - take:
                    left.append((key, lane, t))
                else:
                    moved.append((key, lane - (w - take), t + delta))
            return (w - take, dur, None, None, left), moved

        rx, outx = split(a, u, mx, v)
        ry, outy = split(d, v, my, 0)
        joined = (take, u + v, start, stop, outy + outx)
        if a > d:
            assert stop is None
            arrows[x], arrows[y] = rx, joined
            bot.pop()
            # y may be a start port with no domain occurrence.
            bot.insert(bot.index(x) + 1, y)
        elif d > a:
            assert start is None
            arrows[y], arrows[x] = ry, joined
            top.pop()
            top.insert(top.index(y) + 1, x)
        else:
            ties += 1
            top.pop()
            bot.pop()
            if start is not None and stop is not None:
                assert take == 1
                result[start] = (u + v, stop, end[stop])
                for key, lane, t in joined[-1]:
                    assert lane == 0 and key not in owner
                    owner[key] = (start, t)
            elif start is None:
                top[top.index(y)] = x
                arrows[x] = joined
            else:
                arrows[x] = joined
        winner = x if a > d else y if d > a else None
        if winner is not None:
            strict += 1
            phases += winner != prev
        prev = winner
    assert not bot and ties == b + s and set(result) == heads
    assert set(owner) == wanted | {primary}
    return result, owner, dict(b=b, s=s, ties=ties, strict=strict, phases=phases)


def place(result, owner, primary, selected):
    """Withhold selected arcs, concatenate all other paths by endpoints.

    In the working representation each segment stores its two head IDs,
    elapsed duration and list of requested coordinates with their offsets.
    The explicit Python lists model a linked list of differences.
    """
    if not selected:
        return {}, {}
    n = sum(a for a, e, nxt in result.values())
    asks = {}
    for x in {primary} | {(h - 1) % n for h in selected}:
        h, j = owner[x]
        asks.setdefault(h, []).append((x, j))
    start = {h: (h, h, 0, asks.get(h, [])) for h in result}
    finish = dict(start)
    for h, (c, e, j) in result.items():
        if h in selected:
            continue
        a, _, da, ma = finish.pop(h)
        _, b, db, mb = start.pop(j)
        off = da + c
        merged = (a, b, off + db, ma + [(x, off + t) for x, t in mb])
        start[a] = finish[b] = merged
    assert set(finish) == set(selected)
    at = first = min(selected)
    t, q, src = 0, {}, {}
    while at not in q:
        q[at] = t
        c, e, j = result[at]
        _, at, d, marks = start[j]
        for x, u in marks:
            src[x] = (t + c + u) % n
        t += c + d
    assert t == n and at == first and len(q) == len(selected)
    origin = src[primary]
    return (
        {h: (p - origin) % n for h, p in q.items()},
        {h: (src[(h - 1) % n] - origin) % n for h in selected},
    )


def tests():
    cases = 0
    for sigma, size in ((2, 10), (3, 7)):
        for n in range(2, size + 1):
            for col in product(range(sigma), repeat=n):
                truth = oracle(col, 0)
                if truth is None:
                    continue
                psi = sorted(range(n), key=col.__getitem__)
                expected = {h: z[2:5] for h, z in truth.items()}
                expected[0] = (1, 0, psi[0])
                locations = {}
                for h, (c, _, _) in expected.items():
                    x = h
                    for j in range(c):
                        locations[x] = h, j
                        x = psi[x]
                for p in range(n):
                    res, own, stats = paths(runs(col), p)
                    assert res == expected
                    assert all(locations[x] == a for x, a in own.items())
                    target = {h for h, rec in res.items() if h and (rec[0] >= 3 or h == 1)}
                    for keep in (target, set(truth)):
                        q, source = place(res, own, p, keep)
                        actual = oracle(col, p)
                        assert all((q[h], source[h]) == actual[h][:2] for h in keep)
                    cases += 1
    fib = []
    a, b = 2, 3
    for _ in range(10):
        a, b = b, a + b
        fib.append((a, b, paths([(1, a), (0, b)], 0)[2]))
    print(
        json.dumps(
            dict(
                cases=cases,
                example=paths(runs("1010011100"), 0),
                second=paths(runs("yxccaaaabbbbcc"), 0),
                fib=fib,
            ),
            indent=2,
        )
    )


if __name__ == "__main__":
    tests()
