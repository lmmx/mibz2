"""Shared primitive-block W16 reference routines from the earlier proxy and packet checkers."""


from itertools import groupby

import numpy as np


def rle1(data):
    out = bytearray()
    for byte, run in groupby(data):
        count = sum((1 for _ in run))
        if count > 254:
            raise ValueError('pass --encoded for input with long runs')
        if count >= 4:
            out.extend([byte] * 4)
            out.append(count - 4)
        else:
            out.extend([byte] * count)
    return bytes(out)


class BandList:

    def __init__(self, order):
        self.prev, self.next = ([-1] * len(order), [-1] * len(order))
        for a, b in zip(order, order[1:]):
            self.next[a], self.prev[b] = (b, a)
        self.last = order[-1]

    def remove(self, band):
        left, right = (self.prev[band], self.next[band])
        if left >= 0:
            self.next[left] = right
        if right >= 0:
            self.prev[right] = left
        else:
            self.last = left

    def insert_after(self, band, anchor):
        right = self.next[anchor]
        self.prev[band], self.next[band], self.next[anchor] = (anchor, right, band)
        if right >= 0:
            self.prev[right] = band
        else:
            self.last = band

    def replace(self, old, new):
        a, b = (self.prev[old], self.next[old])
        self.prev[new], self.next[new] = (a, b)
        if a >= 0:
            self.next[a] = new
        if b >= 0:
            self.prev[b] = new
        else:
            self.last = new


def sa_doubling(t, cyclic):
    a = np.frombuffer(t, dtype=np.uint8).astype(np.int64)
    n = len(a)
    rank = a.copy()
    k = 1
    while True:
        if cyclic:
            second = rank[(np.arange(n) + k) % n]
        else:
            second = np.full(n, -1, dtype=np.int64)
            second[:n - k] = rank[k:] if k < n else second[:0]
        order = np.lexsort((second, rank))
        r1 = rank[order]
        r2 = second[order]
        diff = np.concatenate(([1], ((r1[1:] != r1[:-1]) | (r2[1:] != r2[:-1])).astype(np.int64)))
        new = np.empty(n, dtype=np.int64)
        new[order] = np.cumsum(diff) - 1
        rank = new
        if rank.max() == n - 1 or k >= n:
            return order
        k *= 2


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


def marked_grammar(t):
    n = len(t)
    sa = sa_doubling(t, True)
    p = int(np.nonzero(sa == 0)[0][0])
    last = np.frombuffer(t, np.uint8)[(sa - 1) % n]
    raw_starts = [0] + (np.nonzero(last[1:] != last[:-1])[0] + 1).tolist()
    starts = sorted(set(raw_starts + [p, p + 1]) - {n})
    labels = last[starts].tolist()
    r = len(labels)
    m = starts.index(p)
    width = np.diff(starts + [n]).tolist()
    top = BandList(sorted(range(r), key=labels.__getitem__))
    bot = BandList(list(range(r)))
    word = list(range(r))
    rules = [None] * r
    size = [1] * r
    mark = [i == m for i in range(r)]
    while top.last != bot.last:
        a, z = (top.last, bot.last)
        u, v = (word[z], word[a])
        j = len(rules)
        rules.append((u, v))
        size.append(size[u] + size[v])
        mark.append(mark[u] or mark[v])
        if width[a] > width[z]:
            width[a] -= width[z]
            word[z] = j
            bot.remove(z)
            bot.insert_after(z, a)
        elif width[a] < width[z]:
            width[z] -= width[a]
            word[a] = j
            top.remove(a)
            top.insert_after(a, z)
        else:
            top.remove(a)
            bot.remove(z)
            bot.replace(a, z)
            word[z] = j
    root = word[top.last]
    assert size[root] == n, 'model requires a primitive block'
    z = root
    pos = 0
    forest = []
    while rules[z]:
        u, v = rules[z]
        if mark[u]:
            forest.append((pos + size[u], v))
            z = u
        else:
            forest.append((pos, u))
            pos += size[u]
            z = v
    anchor = (pos + 1) % n
    forest.append((pos, z))
    roots = [v for i, v in sorted([((p - anchor) % n, v) for p, v in forest])]
    assert expand(roots, labels, rules) == t
    return (len(raw_starts), roots, rules, size, labels, mark)


def initial(text):
    ranks = sa_doubling(text, True)
    primary = int(np.nonzero(ranks == 0)[0][0])
    last = np.frombuffer(text, np.uint8)[(ranks - 1) % len(text)]
    boundaries = (1 + np.nonzero(last[1:] != last[:-1])[0]).tolist()
    cuts = sorted({0, len(text), primary, primary + 1, *boundaries})
    return last[cuts[:-1]].tolist(), np.diff(cuts).tolist(), cuts.index(primary)


def join(left, right, step):
    if isinstance(left, bytes) and isinstance(right, bytes) and len(left) + len(right) <= 16:
        return left + right
    # Every other join has its own immutable rule identity.
    return step


def compare_trace(labels, widths, primary):
    width = widths.copy()
    ids = list(range(len(width)))
    source = BandList(ids)
    image = BandList(sorted(ids, key=labels.__getitem__))
    words = [bytes([byte]) for byte in labels]
    words[primary] = -1
    trace = []
    while source.last != image.last:
        x, v = source.last, image.last
        a, b = width[x], width[v]
        new_word = join(words[x], words[v], len(trace))
        trace.append((x, v, a, b, words[x], words[v]))
        if a > b:
            width[x] -= b
            image.remove(v)
            image.insert_after(v, x)
            words[v] = new_word
        elif b > a:
            width[v] -= a
            source.remove(x)
            source.insert_after(x, v)
            words[x] = new_word
        else:
            image.remove(v)
            source.remove(x)
            source.replace(v, x)
            words[x] = new_word
    return trace, source.last, words[source.last]
