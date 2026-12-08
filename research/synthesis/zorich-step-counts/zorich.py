"""Zorich step counts of integer interval exchanges (journal 2026-12-08 routing-and-spelling, swarm task T21).

An integer exchange is given by band lengths and two orders of band ids, top (sources, left to right) and
bottom (images, left to right). Right-handed Rauzy induction compares the last band on top (alpha) with the
last on the bottom (beta):

* alpha == beta: the last interval is invariant; it closes and leaves both orders (a closure);
* equal lengths: alpha disappears from top, beta from the bottom tail, and beta takes alpha's bottom place
  (a tie, the contraction that removes one band);
* otherwise the longer one (the winner) absorbs the bands after it in the other order (the losers), one
  elementary Rauzy step per loser in rotation.

A Zorich phase is a maximal run of strict steps with one winner, executed with a power rule: the winner's
length drops by `count * mass` in one move, then by single losers until it is no longer the longer one. The
counter keeps both orders as doubly linked lists, so a tie is O(1) and a phase costs O(losers).

The elementary count is the classical (unaccelerated) number of Rauzy steps; it can be astronomically large.
`zorich = phases + ties + closures` is what T21 compares with d log2 n.
"""
from math import log2


def reduce_bands(lengths, top, bottom):
    """Merge top-adjacent bands that are also bottom-adjacent in the same order (regular cuts)."""
    pos = {x: i for i, x in enumerate(bottom)}
    head = {}
    groups = []
    for x in top:
        if groups and pos[x] == pos[groups[-1][-1]] + 1:
            groups[-1].append(x)
        else:
            groups.append([x])
        head[x] = groups[-1][0]
    new_len = {g[0]: sum(lengths[y] for y in g) for g in groups}
    new_top = [g[0] for g in groups]
    new_bottom = [x for x in bottom if head[x] == x]
    return new_len, new_top, new_bottom


def single_cycle(lengths, top, bottom):
    """Walk the exchange (O(n)); True when it is one cycle on all n rows."""
    start, row = {}, 0
    for x in top:
        start[x] = row
        row += lengths[x]
    n, image, row = row, {}, 0
    for x in bottom:
        image[x] = row
        row += lengths[x]
    shift = []
    for x in top:
        shift.extend([image[x] - start[x]] * lengths[x])
    y, k = 0, 0
    while True:
        y += shift[y]
        k += 1
        if y == 0:
            return k == n


def perm(lengths, top, bottom):
    start, row = {}, 0
    for x in top:
        start[x] = row; row += lengths[x]
    image, row = {}, 0
    for x in bottom:
        image[x] = row; row += lengths[x]
    out = []
    for x in top:
        out.extend(range(image[x], image[x] + lengths[x]))
    return out


def elementary_oracle(lengths, top, bottom):
    """Unaccelerated right-handed Rauzy, one loser at a time: (elementary steps, winner changes, ties)."""
    lam, top, bottom = dict(lengths), list(top), list(bottom)
    steps = phases = ties = closures = 0
    last = None
    while len(top) > 1:
        a, b = top[-1], bottom[-1]
        if a == b:
            top.pop(); bottom.pop(); closures += 1; last = None; continue
        steps += 1
        if lam[a] == lam[b]:
            top.pop(); bottom.pop(); bottom[bottom.index(a)] = b; ties += 1; last = None; continue
        if lam[a] > lam[b]:
            w, O = a, bottom
        else:
            w, O = b, top
        if w != last:
            phases += 1
        last = w
        y = O.pop(); O.insert(O.index(w) + 1, y); lam[w] -= lam[y]
    return steps, phases, ties, closures


class Lists:
    """Two doubly linked orders over band ids, with sentinel ids -1 (head) and -2 (tail)."""

    def __init__(self, order):
        self.prev, self.next = {}, {}
        p = -1
        for x in order:
            self.prev[x] = p
            self.next[p] = x
            p = x
        self.next[p] = -2
        self.prev[-2] = p

    def last(self):
        return self.prev[-2]

    def remove(self, x):
        p, q = self.prev.pop(x), self.next.pop(x)
        self.next[p] = q
        self.prev[q] = p

    def insert_after(self, at, x):
        q = self.next[at]
        self.next[at] = x
        self.prev[x] = at
        self.next[x] = q
        self.prev[q] = x

    def relabel(self, old, new):
        p, q = self.prev.pop(old), self.next.pop(old)
        self.prev[new], self.next[new] = p, q
        self.next[p] = new
        self.prev[q] = new


def zorich(lengths, top, bottom):
    lam = dict(lengths) if isinstance(lengths, dict) else dict(enumerate(lengths))
    T, B = Lists(top), Lists(bottom)
    live = len(top)
    s = dict(phases=0, ties=0, closures=0, rotations=0, elementary=0, max_power=0)
    while live > 1:
        a, b = T.last(), B.last()
        if a == b:
            T.remove(a); B.remove(a); live -= 1
            s['closures'] += 1
            continue
        la, lb = lam[a], lam[b]
        if la == lb:
            T.remove(a); B.remove(b); B.relabel(a, b); live -= 1
            s['ties'] += 1
            s['elementary'] += 1
            continue
        if la > lb:
            w, O = a, B
        else:
            w, O = b, T
        # Walk back from the tail only while the losers' mass stays below the winner: if the mass reaches
        # it, no full rotation fits (count = 0) and the single moves below walk no further than this.
        losers, mass, x, lw = 0, 0, O.last(), lam[w]
        while x != w and mass < lw:
            losers += 1
            mass += lam[x]
            x = O.prev[x]
        count = (lw - 1) // mass if x == w else 0
        s['phases'] += 1
        if count:
            lam[w] -= count * mass
            s['rotations'] += count
            s['elementary'] += count * losers
            s['max_power'] = max(s['max_power'], count)
        while lam[w] > lam[O.last()]:
            y = O.last()
            O.remove(y)
            O.insert_after(w, y)
            lam[w] -= lam[y]
            s['elementary'] += 1
    s['zorich'] = s['phases'] + s['ties'] + s['closures']
    return s


def measure(lengths, top, bottom, reduce=True):
    if not isinstance(lengths, dict):
        lengths = dict(enumerate(lengths))
    d0 = len(top)
    if reduce:
        lengths, top, bottom = reduce_bands(lengths, top, bottom)
    n = sum(lengths[x] for x in top)
    d = len(top)
    s = zorich(lengths, top, bottom)
    s.update(n=n, d0=d0, d=d, dlog=d * log2(n) if n > 1 else 0.0)
    s['ratio'] = s['zorich'] / s['dlog'] if s['dlog'] else 0.0
    s['phase_ratio'] = s['phases'] / s['dlog'] if s['dlog'] else 0.0
    return s


def lf_bands(text):
    """The LF exchange of a text's BWT (sentinel appended, so one cycle): bands are L runs."""
    t = list(text) + [-1]
    n = len(t)
    sa = suffix_array(t)
    L = [t[p - 1] for p in sa]
    runs = []
    for i, c in enumerate(L):
        if runs and runs[-1][0] == c:
            runs[-1][1] += 1
        else:
            runs.append([c, 1])
    lengths = [w for _, w in runs]
    top = list(range(len(runs)))
    bottom = sorted(top, key=lambda i: (runs[i][0], i))
    return lengths, top, bottom


def suffix_array(t):
    """Prefix doubling; t has a unique smallest last symbol."""
    n = len(t)
    rank = list(t)
    sa = sorted(range(n), key=rank.__getitem__)
    k = 1
    while True:
        key = [(rank[i], rank[i + k] if i + k < n else -10**9) for i in range(n)]
        sa.sort(key=key.__getitem__)
        new = [0] * n
        for j in range(1, n):
            new[sa[j]] = new[sa[j - 1]] + (key[sa[j]] != key[sa[j - 1]])
        rank = new
        if rank[sa[-1]] == n - 1:
            return sa
        k *= 2


if __name__ == '__main__':
    # Self-checks: rotations are Euclid; reduction never changes the map; counts agree with the journal's
    # rauzy_sample_check.induce on its own phase/tie definitions.
    import os, sys
    from random import Random
    sys.path.insert(0, os.path.join(os.path.dirname(__file__), '../../../docs/journal/2026-12-08-routing-and-spelling'))
    import rauzy_sample_check as R
    for a, b in [(55, 89), (6765, 10946), (1, 10**12)]:
        s = zorich([a, b], [0, 1], [1, 0])
        leaf = R.Word(1, 0, ((0, 1),))
        _, (ph, ti, ro) = R.induce([a, b], [0, 1], [1, 0], [leaf, leaf])
        assert (s['phases'], s['ties'], s['rotations']) == (ph, ti, ro), (s, ph, ti, ro)
        print((a, b), s)
    rng = Random(20261208)
    checked = 0
    for _ in range(400):
        text = [rng.randrange(rng.choice((2, 3, 4))) for _ in range(rng.randrange(2, 60))]
        lengths, top, bottom = lf_bands(text)
        assert single_cycle(dict(enumerate(lengths)), top, bottom)
        rl, rt, rb = reduce_bands(dict(enumerate(lengths)), top, bottom)
        assert single_cycle(rl, rt, rb)
        s = zorich(lengths, top, bottom)
        leaf = R.Word(1, 0, ((0, 1),))
        _, (ph, ti, ro) = R.induce(lengths, top, bottom, [leaf] * len(top))
        assert (s['phases'], s['ties'], s['rotations']) == (ph, ti, ro)
        assert s['closures'] == 0
        assert perm(rl, rt, rb) == perm(dict(enumerate(lengths)), top, bottom)
        o = elementary_oracle(dict(enumerate(lengths)), top, bottom)
        assert o == (s['elementary'], s['phases'], s['ties'], s['closures']), (o, s)
        checked += 1
    for _ in range(400):
        d = rng.randrange(2, 7)
        top = list(range(d)); bottom = top[:]; rng.shuffle(bottom)
        lengths = {x: rng.randrange(1, 40) for x in top}
        s = zorich(lengths, top, bottom)
        o = elementary_oracle(lengths, top, bottom)
        assert o == (s['elementary'], s['phases'], s['ties'], s['closures']), (o, s)
        checked += 1
    print(f'{checked} BWT exchanges checks: induce agreement, reduction keeps the map, elementary oracle agrees (incl. reducible random IETs)')
