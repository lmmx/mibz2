#!/usr/bin/env python3
"""Independent grouped-port model for the open Phi paths, including full turns.

Constructor input is only ordered (letter, width) records, primary and optional
selected heads. Python lists and slices model endpoint edits, offset-linked
mark lists and contiguous subranges of two external port arrays. Work counts
are logical contraction counts, independent of Python list costs.
"""

from dataclasses import dataclass, field
from itertools import product
import json


@dataclass(eq=False)
class Arrow:
    width: int
    time: int
    start: list = field(default_factory=list)
    stop: list = field(default_factory=list)
    marks: list = field(default_factory=list)

    def port(self):
        return bool(self.start or self.stop)

    def suffix(self, take):
        """Extract rightmost lanes, leaving the prefix in this record."""
        self.width -= take
        w = self.width
        out = Arrow(take, self.time, self.start[w:], self.stop[w:])
        self.start, self.stop = self.start[:w], self.stop[:w]
        old, self.marks = self.marks, []
        for rank, lane, t in old:
            if lane < w:
                self.marks.append((rank, lane, t))
            else:
                out.marks.append((rank, lane - w, t))
        return out


def initial(records, primary, selected):
    cuts, n = [], 0
    for symbol, w in records:
        assert w >= 1
        cuts.append((symbol, n, w))
        n += w
    assert 0 <= primary < n
    bands, end, e = [], {}, 0
    for symbol, h, w in sorted(cuts):
        bands.append((e, h, w))
        end[e] = h
        e += w
    heads = set(end.values())
    unit = heads.intersection(end)
    res = {x: (1, x, end[x]) for x in unit}
    targets = heads if selected is None else set(selected)
    assert targets <= heads
    wanted = {(h - 1) % n for h in targets} | {primary}
    # A mark in a start port already has its exact membership.
    own = {x: (x, 0) for x in wanted.intersection(heads)}
    top, bot = [], []
    b = 0
    for e, h, w in bands:
        if e not in unit:
            top.append((e, Arrow(1, 0, stop=[e])))
        if h not in unit:
            bot.append((h, Arrow(1, 1, start=[h])))
        if w > 1:
            b += 1
            a = Arrow(w - 1, 1)
            last = h + w - 1
            if last in wanted:
                a.marks.append((last, w - 2, 0))
            if h < primary < last:
                a.marks.append((primary, primary - h - 1, 0))
            top.append((e + 1, a))
            bot.append((h + 1, a))

    def grouped(order):
        out = []
        for _, a in sorted(order):
            if a.port() and out and out[-1].port():
                p = out[-1]
                assert p.time == a.time and not a.marks
                p.width += a.width
                p.start.extend(a.start)
                p.stop.extend(a.stop)
            else:
                out.append(a)
        return out

    return grouped(top), grouped(bot), end, res, own, wanted, b, len(heads) - len(unit)


def paths(records, primary, selected=None):
    """Return path map, flank memberships, and logical steps by schedule."""
    top, bot, end, result, owner, wanted, b, s = initial(records, primary, selected)
    z = strict_internal = revisits = scalar = distinct = phases = 0
    while top:
        x, y = top[-1], bot[-1]  # outgoing (domain), incoming (image)
        assert x is not y
        domain_wins = x.width > y.width
        win, active = (x, bot) if domain_wins else (y, top)
        if x.width != y.width and not win.port():
            phases += 1
            # Visit each distinct strict loser once. A complete turn is
            # certified by reaching the unchanged winner in the other list.
            moved, D, turns = [], 0, 0
            for item in reversed(active):
                if item is win:
                    turns = (win.width - 1) // D
                    break
                if D + item.width >= win.width:
                    break
                moved.append(item)
                D += item.width
            assert moved
            extra = win.width - turns * D
            prefix = d = 0
            for item in moved:
                if d + item.width >= extra:
                    break
                prefix += 1
                d += item.width
            debit = turns * D + d
            assert 0 < debit < win.width
            transfer, old_width = win.marks, win.width
            win.width -= debit
            win.marks = []
            todo = []
            for rank, lane, t in transfer:
                assert rank == primary or lane == old_width - 1
                if lane < win.width:
                    win.marks.append((rank, lane, t))
                else:
                    lap, depth = divmod(old_width - 1 - lane, D)
                    todo.append((rank, lap, depth, t))
            before = 0
            for j, item in enumerate(moved):
                times = turns + (j < prefix)
                assert times > 0
                strict_internal += times
                distinct += 1
                revisits += times - 1
                scalar += times * (item.width if item.port() else 1)
                u, w = item.time, item.width
                # New path is Y X^times for a domain winner X,
                # or X^times Y for an image winner X.
                if not domain_wins:
                    item.marks = [(r, lane, t + times * win.time) for r, lane, t in item.marks]
                for rank, lap, depth, t in todo:
                    if before <= depth < before + w:
                        assert lap < times
                        lane = w - 1 - (depth - before)
                        off = u + lap * win.time if domain_wins else (times - 1 - lap) * win.time
                        item.marks.append((rank, lane, t + off))
                item.time += times * win.time
                before += w
            if prefix:
                tail = active[-prefix:]
                del active[-prefix:]
                at = active.index(win) + 1
                active[at:at] = tail
            continue

        # A tie or a strict port winner retires one interior arrow, or
        # completes a batch of paths. The new arrow inherits the original
        # incoming domain position and the original outgoing image position.
        take = min(x.width, y.width)
        scalar += take if x.port() or y.port() else 1
        distinct += 1
        xo, yi = x.suffix(take), y.suffix(take)
        if not x.width:
            top.pop()
        if not y.width:
            bot.pop()
        joined = Arrow(
            take,
            yi.time + xo.time,
            yi.start,
            xo.stop,
            yi.marks + [(r, lane, t + yi.time) for r, lane, t in xo.marks],
        )
        if not joined.start:
            assert not y.width
            top[top.index(y)] = joined
        if not joined.stop:
            assert not x.width
            bot[bot.index(x)] = joined
        if joined.start and joined.stop:
            z += 1
            assert len(joined.start) == len(joined.stop) == take
            for i in reversed(range(take)):
                h, e = joined.start[i], joined.stop[i]
                result[h] = (joined.time, e, end[e])
            for rank, lane, t in joined.marks:
                assert rank not in owner and (lane == take - 1 or rank == primary)
                owner[rank] = (joined.start[lane], t)
    assert not bot and set(result) == set(end.values()) and set(owner) == wanted
    assert z <= s and distinct + revisits == b + z + strict_internal <= scalar
    return (
        result,
        owner,
        dict(
            b=b,
            s=s,
            z=z,
            K_i=strict_internal,
            steps=distinct + revisits,
            revisits=revisits,
            distinct=distinct,
            phases=phases,
            scalar=scalar,
        ),
    )


def tests():
    from phi_paths import paths as scalar_paths
    from selective_phi import oracle, runs

    counters = dict(
        cases=0, strict_savings=0, turn_savings=0, scalar_steps=0, grouped_steps=0, distinct_steps=0
    )
    for sigma, size in ((2, 10), (3, 7)):
        for n in range(2, size + 1):
            for col in product(range(sigma), repeat=n):
                truth = oracle(col, 0)
                if truth is None:
                    continue
                rec = runs(col)
                for primary in range(n):
                    res, own, cost = paths(rec, primary)
                    original, allmarks, stats = scalar_paths(rec, primary)
                    assert (res, own) == (original, allmarks)
                    assert cost["scalar"] == stats["ties"] + stats["strict"]
                    counters["cases"] += 1
                    counters["strict_savings"] += cost["steps"] < cost["scalar"]
                    counters["turn_savings"] += cost["revisits"] > 0
                    counters["scalar_steps"] += cost["scalar"]
                    counters["grouped_steps"] += cost["steps"]
                    counters["distinct_steps"] += cost["distinct"]
    print(json.dumps(counters, indent=2))


if __name__ == "__main__":
    tests()
