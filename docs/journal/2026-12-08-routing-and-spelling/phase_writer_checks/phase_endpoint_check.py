"""Verify phase discovery with two absolute starts per band on primitive marked cyclic columns.

The production-like operation uses integral division, one linked walk over distinct
losers and one suffix splice. The optional oracle replays and validates every
represented cut. Counts are analytical operation counts, not machine timings.
"""

import argparse
from collections import Counter
from itertools import product
from math import gcd
from pathlib import Path

from phase_reference import initial
from phase_reference import BandList, rle1


def starts(order, widths):
    result = [0] * len(widths)
    offset = 0
    for band in order:
        result[band] = offset
        offset += widths[band]
    return result


class Geometry:
    def __init__(self, labels, widths, primary):
        self.width = list(widths)
        ids = list(range(len(widths)))
        sorted_ids = sorted(ids, key=labels.__getitem__)
        self.order = [BandList(ids), BandList(sorted_ids)]
        self.start = [starts(ids, widths), starts(sorted_ids, widths)]
        self.live = sum(widths)
        self.mark = primary

    def front(self):
        return self.order[0].last, self.order[1].last

    def scalar(self):
        left, right = self.front()
        assert left != right
        a, b = self.width[left], self.width[right]
        record = (left, right, a, b, self.mark)
        self.live -= min(a, b)
        if a == b:
            self.order[1].remove(right)
            self.order[0].remove(left)
            self.order[0].replace(right, left)
            self.start[0][left] = self.start[0][right]
            if self.mark == right:
                self.mark = left
            return record
        winner_side = int(a < b)
        winner, loser = (right, left) if winner_side else (left, right)
        other = 1 - winner_side
        self.width[winner] -= self.width[loser]
        self.start[other][loser] = self.start[other][winner] + self.width[winner]
        if self.mark == winner:
            raise AssertionError("singleton marked winner cannot strictly win")
        self.order[other].remove(loser)
        self.order[other].insert_after(loser, winner)
        return record

    def check_coordinates(self):
        for side in (0, 1):
            cursor = self.live
            order = self.order[side]
            band = order.last
            while band >= 0:
                cursor -= self.width[band]
                assert self.start[side][band] == cursor
                band = order.prev[band]
            assert cursor == 0

    def phase(self, oracle):
        left, right = self.front()
        a, b = self.width[left], self.width[right]
        assert a != b and left != right and self.mark not in (left, right)
        winner_side = int(a < b)
        winner = right if winner_side else left
        other = 1 - winner_side
        order = self.order[other]
        position = self.start[other]
        width = self.width[winner]
        end = position[winner] + width
        ring_mass = self.live - end
        assert ring_mass > 0
        if position[self.mark] >= end:
            laps = 0
            budget = min(width - 1, self.live - position[self.mark] - self.width[self.mark])
        else:
            laps, budget = divmod(width - 1, ring_mass)

        limit = self.live - budget
        band = order.last
        visited = []
        partial = 0
        partial_mass = 0
        while band != winner:
            extra = position[band] >= limit
            if not laps and not extra:
                break
            assert band != self.mark
            visited.append(band)
            if extra:
                partial += 1
                partial_mass += self.width[band]
            position[band] -= (laps + int(extra)) * ring_mass
            band = order.prev[band]
        k = laps * len(visited) + partial
        assert k >= 1
        remaining = width
        # Only the oracle loops over repeated visits.
        for step in range(k):
            loser = visited[step % len(visited)]
            front = (loser, winner) if winner_side else (winner, loser)
            pair_width = (
                (self.width[loser], remaining) if winner_side else (remaining, self.width[loser])
            )
            assert oracle.scalar() == (*front, *pair_width, self.mark)
            remaining -= self.width[loser]
        reduction = laps * ring_mass + partial_mass
        assert remaining == width - reduction
        self.width[winner] -= reduction
        self.live -= reduction

        if partial:
            first, last = visited[partial - 1], visited[0]
            before = order.prev[first]
            if before != winner:
                successor = order.next[winner]
                order.next[before] = -1
                order.last = before
                order.next[winner], order.prev[first] = first, winner
                order.next[last], order.prev[successor] = successor, last
        assert self.front() == oracle.front() and self.live == oracle.live
        for loser in visited:
            assert position[loser] == oracle.start[other][loser]
        next_left, next_right = self.front()
        if next_left != next_right and self.mark not in (next_left, next_right):
            p, q = self.width[next_left], self.width[next_right]
            assert p == q or int(p < q) != winner_side or self.front()[winner_side] != winner
        return k, len(visited), laps, winner_side


def check(args, exhaustive=False):
    actual = Geometry(*args)
    oracle = Geometry(*args)
    totals = Counter()
    while True:
        if exhaustive:
            actual.check_coordinates()
            oracle.check_coordinates()
        x, y = actual.front()
        if x == y:
            assert actual.live == 1 and actual.mark == x and actual.front() == oracle.front()
            return totals
        if actual.width[x] == actual.width[y] or actual.mark in (x, y):
            assert actual.scalar() == oracle.scalar()
            totals["ties or marked"] += 1
            continue
        k, unique, laps, side = actual.phase(oracle)
        totals["strict unmarked visits"] += k
        totals["strict unmarked distinct within phase"] += unique
        totals["strict unmarked phases"] += 1
        totals["phases with multiple visits to one loser"] += k != unique
        totals["repeated loser visits"] += k - unique
        if k >= 2:
            totals["savings at 2"] += k - 1
            totals["phases at 2"] += 1
        if k >= 8:
            totals["savings at 8"] += k - 1


def witnesses():
    for j in range(3, 100, 2):
        h = 2 * j
        w = 3 * j + 1
        labels = list(range(2, h + 2)) + [0, 1]
        assert gcd(3 * h, w + 1) == 1
        for altered in (False, True):
            # Ascending index is opposite the phase traversal order.
            a = [3] * h
            if altered:
                a[-2] += 1
                a[1] -= 1
            params = labels, a + [1, w], h
            model, oracle = Geometry(*params), Geometry(*params)
            k, distinct, _, side = model.phase(oracle)
            assert k == j - int(altered) and distinct == k and side == 0


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("paths", nargs="*")
    ap.add_argument("--check", action="store_true")
    opt = ap.parse_args()
    if opt.check:
        witnesses()
        total = Counter()
        for alphabet, nmax in ((2, 10), (3, 7)):
            for length in range(1, nmax + 1):
                for w in product(range(alphabet), repeat=length):
                    text = bytes(w)
                    if (text + text).find(text, 1) == length:
                        total.update(check(initial(text), True))
                        total["primitive words"] += 1
        print("exhaustive", dict(total), flush=True)
    for path in opt.paths:
        raw = Path(path).read_bytes()[:200000]
        print(Path(path).name, dict(check(initial(rle1(raw)))), flush=True)
