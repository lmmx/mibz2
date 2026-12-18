"""Unmodified charts/paths extracted from 026d55c0783345c6e8e6f6df48f21b50cfdf0a8a
docs/journal/2026-12-08-routing-and-spelling/selective_phi/{selective_phi,phi_paths}.py. Python list model, not timings.
"""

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
