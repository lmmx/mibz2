#!/usr/bin/env python3
"""Primitive cyclic RLBWT -> placements plus a payload-free word DAG.

The geometric lists, mark lists and unbalanced port trees are reference
objects. Only handles are moved for spelling. No full factor tape, suffix
array or expanded psi is used. The test driver separately builds oracles.
"""

from collections import Counter
from dataclasses import dataclass, field
from gap_words import scan, geometry


class Words:
    def __init__(self):
        self.ops = [("empty", 0, 0)]
        self.length = [0]
        self.weight = [0]  # number of logical port factors when used as a tag
        self.height = [0]
        self.count = Counter()

    def make(self, op, a, b, length, weight, height):
        self.ops.append((op, a, b))
        self.length.append(length)
        self.weight.append(weight)
        self.height.append(height)
        self.count[op] += 1
        return len(self.ops) - 1

    def literal(self, c):
        return self.make("literal", c, 0, 1, 1, 0)

    def cat(self, a, b, internal=False):
        if not a or not b:
            return a or b
        return self.make(
            "internal" if internal else "tag",
            a,
            b,
            self.length[a] + self.length[b],
            1 if internal else self.weight[a] + self.weight[b],
            1 + max(self.height[a], self.height[b]),
        )

    def repeat(self, a, k):
        assert a and k > 0
        if k == 1:
            return a
        return self.make("power", a, k, self.length[a] * k, self.weight[a] * k, 1 + self.height[a])


@dataclass(eq=False)
class Inside:
    w: int
    ref: int
    marks: list = field(default_factory=list)  # rank, lane, offset


@dataclass(eq=False)
class Ports:
    w: int
    start: bool
    ref: int = 0
    marks: list = field(default_factory=list)  # rank, lane, lag minus tag length
    children: tuple = ()
    labels: tuple = ()  # (backing array, first index)

    def extend(self, words, new):
        self.ref = words.cat(self.ref, new) if self.start else words.cat(new, self.ref)

    def split(self, k, words):
        """Return prefix and suffix. Skip fully covered subtrees."""
        assert 0 < k <= self.w
        if k == self.w:
            return None, self
        words.count["split"] += 1
        path = []
        cur = self
        while cur.children:
            words.count["push"] += 1
            a, b = cur.children
            before = words.length[a.ref], words.length[b.ref]
            for rank, i, off in cur.marks:
                j = int(i >= a.w)
                cur.children[j].marks.append((rank, i - j * a.w, off - before[j]))
            a.extend(words, cur.ref)
            b.extend(words, cur.ref)
            if k == b.w:
                break
            if k < b.w:
                path.append((True, a))
                cur = b
            else:
                path.append((False, b))
                k -= b.w
                cur = a
        else:
            w = cur.w - k
            arr, lo = cur.labels
            a = Ports(w, cur.start, cur.ref, labels=cur.labels)
            b = Ports(k, cur.start, cur.ref, labels=(arr, lo + w))
            for rank, i, off in cur.marks:
                if i < w:
                    a.marks.append((rank, i, off))
                else:
                    b.marks.append((rank, i - w, off))
        for left, node in reversed(path):
            if left:
                a = merge(node, a)
            else:
                b = merge(b, node)
        return a, b

    def read(self, words):
        """Yield final label, handle and mark distances, in scalar order."""
        stack = [(self, 0, 0)]
        by_lane = {}
        while stack:
            cur, outer, base = stack.pop()
            ref = words.cat(cur.ref, outer) if self.start else words.cat(outer, cur.ref)
            for rank, lane, off in cur.marks:
                by_lane.setdefault(base + lane, []).append((rank, off + words.length[ref]))
            if cur.children:
                a, b = cur.children
                stack.extend([(a, ref, base), (b, ref, base + a.w)])
            else:
                labels, lo = cur.labels
                for j in reversed(range(cur.w)):
                    yield labels[lo + j], ref, by_lane.pop(base + j, [])
        assert not by_lane


def merge(a, b):
    assert a.start == b.start
    return Ports(a.w + b.w, a.start, children=(a, b))


def attach(words, loser, domain, win, k, transfers):
    """Apply k visits by the same internal winner. All offsets are zero-based."""
    t = words.length[win.ref]
    factor = words.repeat(win.ref, k)
    costs = words.count
    if isinstance(loser, Ports):
        assert loser.start == domain
        loser.extend(words, factor)
        costs["U"] += 1
        costs["K"] += k * loser.w
        for rank, j, lap, offset in transfers:
            lag = (k - lap) * t - offset if domain else (k - 1 - lap) * t + offset
            loser.marks.append((rank, j, lag - words.length[loser.ref]))
    else:
        costs["M"] += k
        old = words.length[loser.ref]
        if not domain:
            loser.marks = [(r, j, v + k * t) for r, j, v in loser.marks]
        for rank, j, lap, offset in transfers:
            off = old + lap * t if domain else (k - 1 - lap) * t
            loser.marks.append((rank, j, offset + off))
        loser.ref = (
            words.cat(loser.ref, factor, True) if domain else words.cat(factor, loser.ref, True)
        )


def contract(records, primary):
    n, dom, img, alphabet, keys = scan(records)
    assert 0 <= primary < n
    top, bot, term = geometry(n, dom, img)
    words = Words()
    owner, end, paths = {}, {}, {}
    for lo, hi, ordinal, unit in term:
        assert ordinal == len(end)
        for e in range(lo, hi):
            h, c = next(keys)
            end[e] = h, c
            if unit:
                paths[e] = 0, 0, e
    wanted = {(h - 1) % n for h, c in end.values()} | {primary}
    for h, c in end.values():
        if h in wanted:
            owner[h] = h, 0
    bands = []
    for lo, hi, i in img:
        v = Inside(hi - lo, words.literal(alphabet[i][0]))
        if hi - 1 in wanted:
            v.marks.append((hi - 1, v.w - 1, 0))
        if lo <= primary < hi - 1:
            v.marks.append((primary, primary - lo, 0))
        bands.append(v)

    def init(seq, start):
        for val in seq:
            if isinstance(val, int):
                yield bands[val]
            else:
                array = [i for lo, hi in val for i in range(lo, hi)]
                yield Ports(len(array), start, labels=(array, 0))

    def group(side):
        acc = []
        for item in side:
            if acc and isinstance(acc[-1], Ports) and isinstance(item, Ports):
                item = merge(acc.pop(), item)
                words.count["merge"] += 1
            acc.append(item)
        side[:] = acc

    def pop(side, take):
        prefix, taken = side.pop().split(take, words)
        if prefix:
            side.append(prefix)
        return taken

    def complete(start, stop):
        words.count["Z"] += 1
        for (h, a, left), (e, b, right) in zip(start.read(words), stop.read(words)):
            assert h not in paths
            paths[h] = a, b, e
            cut = 1 + words.length[a]
            for marks, sign in ((left, -1), (right, 1)):
                for rank, lag in marks:
                    assert rank not in owner
                    owner[rank] = h, cut + sign * lag

    top, bot = list(init(top, False)), list(init(bot, True))
    while top:
        group(top)
        group(bot)
        x, y = top[-1], bot[-1]
        assert x is not y
        d = x.w > y.w
        win, side = (x, bot) if d else (y, top)
        if x.w != y.w and isinstance(win, Inside):
            span, q, losers = 0, 0, []
            for a in reversed(side):
                if a is win:
                    q = (win.w - 1) // span
                    break
                if span + a.w >= win.w:
                    break
                losers.append(a)
                span += a.w
            assert losers
            count = extra = 0
            for a in losers:
                if extra + a.w >= win.w - q * span:
                    break
                count += 1
                extra += a.w
            old = win.w
            win.w -= q * span + extra
            pending, previous = {}, win.marks
            win.marks = []
            for rank, i, t in previous:
                if i < win.w:
                    win.marks.append((rank, i, t))
                else:
                    lap, depth = divmod(old - 1 - i, span)
                    pending.setdefault(depth, []).append((rank, lap, t))
            p = 0
            for j, a in enumerate(losers):
                transfers = []
                for key in list(pending):
                    if key < p + a.w:
                        for rank, lap, t in pending.pop(key):
                            transfers.append((rank, a.w - 1 - (key - p), lap, t))
                attach(words, a, d, win, q + int(j < count), transfers)
                p += a.w
            assert not pending
            if count:
                moved = side[-count:]
                del side[-count:]
                i = side.index(win) + 1
                side[i:i] = moved
            continue

        size = min(x.w, y.w)
        if isinstance(x, Ports) and isinstance(y, Ports):
            complete(pop(bot, size), pop(top, size))
        elif isinstance(x, Ports) or isinstance(y, Ports):
            w, side, other = (y, top, bot) if isinstance(x, Ports) else (x, bot, top)
            port = pop(side, size)
            retired = other.pop()
            assert retired is w
            attach(words, port, w is x, w, 1, [(r, i, 0, t) for r, i, t in w.marks])
            side[side.index(w)] = port
        else:
            assert x.w == y.w
            top.pop()
            bot.pop()
            attach(words, y, True, x, 1, [(r, i, 0, t) for r, i, t in x.marks])
            bot[bot.index(x)] = y
    assert not bot and set(owner) == wanted and len(paths) == len(records)
    cert = {
        h: (words.length[a] + words.length[b] + 1, e, end[e][0]) for h, (a, b, e) in paths.items()
    }
    assert sum(v[0] for v in cert.values()) == n
    assert sum(words.weight[a] + words.weight[b] for a, b, e in paths.values()) == words.count["K"]
    words.count["A"] = words.count["internal"] + words.count["U"] + words.count["Z"]
    return words, paths, cert, owner, end
