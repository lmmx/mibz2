#!/usr/bin/env python3
"""Compressed initial geometry and marked-path spelling cross-check.

This is an order and accounting oracle. Python lists, explicit port fragments,
lazy lists of word IDs and unaccelerated rotations simplify testing. No claim
of constant-time rope operations. The all-head output is separately charged.
"""

from collections import Counter
from dataclasses import dataclass, field
from itertools import chain, product
import json

from at1 import closed, families, oracle_setup
from regroup import paths as grouped
from selective_phi import runs


def scan(records):
    """Appends in column order. The input is already coalesced."""
    counts, heads, wide = Counter(), {}, {}
    image, n, words = [], 0, []
    for c, w in records:
        heads.setdefault(c, []).append(n)
        if w > 1:
            idx = len(words)
            words.append((c,))
            image.append((n + 1, n + w, idx))
            wide.setdefault(c, []).append((counts[c] + 1, w - 1, idx))
        counts[c] += w
        n += w
    # Fixed alphabet. Numeric and string symbols are both used in tests.
    base, domain = 0, []
    order = sorted(counts)
    for c in order:
        for q, d, idx in wide.get(c, ()):
            domain.append((base + q, base + q + d, idx))
        base += counts[c]
    return n, domain, image, words, ((h, c) for c in order for h in heads[c])


def geometry(n, dom, img):
    """Merge only the two wide lists. No per-singleton or per-port loop."""

    def ends(arr):
        for lo, hi, idx in arr:
            yield lo, idx
            yield hi, None
        yield n, None

    it, jt = ends(dom), ends(img)
    a, i = next(it)
    b, j = next(jt)
    p, x, y, ordinal = 0, None, None, 0
    top, bot, terminal_ranges = [], [], []

    # A block is a list of disjoint rank intervals, an internal ID is int.
    def port(side, p, q):
        if not side or isinstance(side[-1], int):
            side.append([])
        side[-1].append((p, q))

    while p < n:
        if a == p:
            x = i
            if i is not None:
                top.append(i)
            a, i = next(it)
        if b == p:
            y = j
            if j is not None:
                bot.append(j)
            b, j = next(jt)
        q = min(a, b)
        if x is None:
            terminal_ranges.append((p, q, ordinal, y is None))
            ordinal += q - p
            if y is not None:
                port(top, p, q)
        elif y is None:
            port(bot, p, q)
        p = q
    return top, bot, terminal_ranges


@dataclass(eq=False)
class Band:
    size: int
    ref: int


@dataclass(eq=False)
class Bundle:
    size: int
    # Childless nodes store a vector of port labels, children store subtrees.
    labels: list = field(default_factory=list)
    children: list = field(default_factory=list)
    tag: list = field(default_factory=list)

    def split(self, k):
        """Take the last k, mutating the prefix. Push tags only at a seam."""
        if k == self.size:
            return None, self
        assert 0 < k < self.size
        if self.labels:
            end = Bundle(k, self.labels[-k:], tag=self.tag[:])
            self.size -= k
            del self.labels[-k:]
            return self, end
        l, r = self.children
        l.tag.extend(self.tag)
        r.tag.extend(self.tag)
        if k == r.size:
            return l, r
        if k < r.size:
            a, b = r.split(k)
            return merge(l, a), b
        a, b = l.split(k - r.size)
        return a, merge(b, r)

    def read(self):
        stack = [(self, [])]
        while stack:
            node, newer = stack.pop()
            history = node.tag + newer
            if node.labels:
                for i in reversed(node.labels):
                    yield i, history
            else:
                for child in node.children:
                    stack.append((child, history))


def merge(l, r):
    return Bundle(l.size + r.size, children=[l, r])


def words(records):
    n, dom, img, rule, buckets = scan(records)
    top, bot, ranges = geometry(n, dom, img)
    # From here on the oracle explicitly enumerates output labels.
    terminal, tape = {}, {}
    for lo, hi, first, unit in ranges:
        assert len(terminal) == first
        for e in range(lo, hi):
            terminal[e] = next(buckets)
            if unit:
                tape[e] = ([], e)
    assert next(buckets, None) is None and len(terminal) == len(records)
    links = [Band(hi - lo, i) for lo, hi, i in img]

    def expand(order):
        for part in order:
            if isinstance(part, int):
                yield links[part]
            else:
                labels = list(chain.from_iterable(range(l, r) for l, r in part))
                yield Bundle(len(labels), labels)

    top, bot = list(expand(top)), list(expand(bot))
    calls = moved = z = 0

    def group(seq):
        new = []
        for v in seq:
            if new and isinstance(v, Bundle) and isinstance(new[-1], Bundle):
                new[-1] = merge(new[-1], v)
            else:
                new.append(v)
        seq[:] = new

    def pop(seq, k):
        rest, taken = seq.pop().split(k)
        if rest:
            seq.append(rest)
        return taken

    while top:
        group(top)
        group(bot)
        x, y = top[-1], bot[-1]
        assert x is not y
        a, d = x.size, y.size
        if isinstance(x, Bundle) and isinstance(y, Bundle):
            k = min(a, d)
            stop, start = pop(top, k), pop(bot, k)
            z += 1
            for (h, f), (e, g) in zip(start.read(), stop.read()):
                assert h not in tape
                tape[h] = (f + g[::-1], e)
        elif isinstance(x, Bundle) or isinstance(y, Bundle):
            win, side, other = (y, top, bot) if isinstance(x, Bundle) else (x, bot, top)
            k = min(a, d)
            part = pop(side, k)
            part.tag.append(win.ref)
            calls += 1
            moved += k
            win.size -= k
            pos = side.index(win)
            if win.size:
                side.insert(pos + 1, part)
            else:
                other.pop()
                side[pos] = part
        else:
            ref = len(rule)
            rule.append((y.ref, x.ref))
            if a == d:
                top.pop()
                bot.pop()
                top[top.index(y)] = x
                x.ref = ref
            else:
                win, side = (x, bot) if a > d else (y, top)
                lose = side.pop()
                win.size -= lose.size
                lose.ref = ref
                side.insert(side.index(win) + 1, lose)
    # Terminal letter is L[next head], kept outside the factor grammar.
    assert not bot and len(tape) == len(records)
    return tape, terminal, rule, dict(M=len(rule) - len(img), K=moved, port_updates=calls, zips=z)


def audit(column):
    truth = oracle_setup(column)
    if truth is None:
        return None
    sa, owners, expected = truth
    f = sorted(column)
    rec = runs(column)
    tape, term, rule, cost = words(rec)
    check, _, replay = grouped(rec, 0)
    full = closed(rec)
    assert cost["M"] == full["M"] and cost["K"] == full["K"]
    assert cost["K"] == sum(len(t) for t, e in tape.values())
    assert cost["zips"] == replay["z"]
    # Regrouping immediately can combine two port runs across a turn seam.
    assert cost["M"] + cost["port_updates"] + cost["zips"] <= replay["actions"] + replay["revisits"]
    expanded = []
    for word in rule:
        expanded.append(list(word) if len(word) == 1 else expanded[word[0]] + expanded[word[1]])
    result = {}
    for h, (factors, e) in tape.items():
        body = list(chain.from_iterable(expanded[i] for i in factors))
        dest, c = term[e]
        assert (len(body) + 1, e, dest) == expected[h]
        result[h] = body + [c]
        assert c == f[e]
    for x, (h, j) in owners.items():
        assert result[h][j] == f[x]
    assert check == expected
    assert [h for h in tape if tape[h][0]] == [h for h in check if expected[h][0] > 1]
    return dict(columns=1, n=len(column), r=len(rec), **cost)


if __name__ == "__main__":
    out = {}
    for sig, limit in ((2, 14), (3, 9)):
        acc = Counter()
        for size in range(1, limit + 1):
            for col in product(range(sig), repeat=size):
                acc.update(audit(col) or {})
        out[str(sig)] = acc
    acc = Counter()
    for name, col, rho in families():
        acc.update(audit(col))
    out["structured"] = acc
    print(json.dumps(out, indent=2, sort_keys=True))
