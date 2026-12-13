#!/usr/bin/env python3
"""Finite semantic checks for the ordinary Open endpoint phase.

Use Python 3 with assertions enabled. No decoder timings or production patches.
The reference creates records from byte strings. The candidate uses handles and
packed records only. Synthetic two-list states share the retained cut.
"""
from collections import Counter
from itertools import product
import json
from random import Random

ID_BITS = 22
MASK = (1 << ID_BITS) - 1
SAT = 1023
MAX = (1 << 32) - 1
LENGTHS = list(range(18)) + [31, 255, 1022, 1023, 1024, 2001]
counts = Counter()


def halves(n):
    return tuple((n >> (32 * j)) & MAX for j in range(4))


def reference(a, b, cursor):
    # Handles, uncompressed spellings and fresh cursor. No saturation shortcuts.
    if not a[0]:
        return b, None
    if not b[0]:
        return a, None
    z = a[1] + b[1]
    n = len(z)
    if n < 16:
        data = z.ljust(15, b'\0') + bytes([n])
        rec = tuple(int.from_bytes(data[i:i + 4], 'little') for i in range(0, 16, 4))
    else:
        rec = (a[0] & MASK, b[0] & MASK, n, MAX)
    return ((min(n, SAT) << ID_BITS) | (257 + cursor), z), rec


def seed(n, salt, arena):
    # Internally valid existing records, built with the independent oracle.
    z = bytes((salt + 173 * j) % 256 for j in range(n))
    def build(i, j):
        if i == j:
            return 0, b''
        if j == i + 1:
            return (1 << ID_BITS) | (1 + z[i]), z[i:j]
        mid = (i + j) // 2
        left = build(i, mid)
        right = build(mid, j)
        pair, rec = reference(left, right, len(arena))
        arena.append(rec)
        return pair
    return build(0, n)


def length(h, arena):
    tag = h >> 22
    return arena[(h & MASK) - 257][2] if tag == SAT else tag


def payload(h, arena):
    i = h & MASK
    if i <= 256:
        assert i
        return i - 1
    r = arena[i - 257]
    return r[0] | r[1] << 32 | r[2] << 64 | (r[3] & 0xffffff) << 96


class Fixed:
    def __init__(self, h, side, arena):
        self.h = h
        self.i = h & MASK
        self.a = length(h, arena)
        self.a_first = side == 1
        self.data = None

    def join(self, v, arena):
        if not self.h:
            return v
        if not v:
            return self.h
        b = length(v, arena)
        n = self.a + b
        if n < 16:
            if self.data is None:
                self.data = payload(self.h, arena)
            other = payload(v, arena)
            if self.a_first:
                bits = self.data | (other << (8 * self.a))
            else:
                bits = other | (self.data << (8 * b))
            record = halves(bits | (n << 120))
        else:
            i, j = self.i, v & MASK
            record = (i, j, n, MAX) if self.a_first else (j, i, n, MAX)
        result = 257 + len(arena)
        arena.append(record)
        return result | (min(n, SAT) << 22)


def join_tests():
    arena = []
    words = {(i, p): seed(i, p, arena) for i in LENGTHS for p in (0, 255)}
    for side, i, p in product((0, 1), LENGTHS, (0, 255)):
        x = words[i, p]
        fix = Fixed(x[0], side, arena)
        for j in reversed(LENGTHS):
            y = words[j, 255 - p]
            at = len(arena)
            expect, rec = reference(x, y, at) if side else reference(y, x, at)
            got = fix.join(y[0], arena)
            assert expect[0] == got
            assert arena[at:] == ([] if rec is None else [rec])
            counts['join_cases'] += 1
            counts['join_' + ('empty' if rec is None else
                              'long' if rec[3] == MAX else 'inline')] += 1
        if i == 0 or i >= 15:
            assert fix.data is None


def check_cut(orders, widths, m, left):
    for order in orders:
        ends = [0]
        for i in order:
            ends.append(ends[-1] + widths[i])
        assert m in ends and ends[-1] == left + m
        if left:
            assert 0 < widths[order[-1]] <= left

def phase_tests():
    rng = Random(112051)
    for _ in range(2500):
        # Two equal-mass prefix populations and a random common population.
        t, n = rng.randrange(1, 4), rng.randrange(1, 10)
        pre0, pre1 = list(range(t)), list(range(t, 2 * t))
        common = list(range(2 * t, 2 * t + n))
        aw = [rng.randint(1, 6) for _ in pre0]
        rng.shuffle(pre1)
        widths = aw + aw + [rng.randrange(1, 30) for _ in common]
        m = sum(aw)
        left = sum(widths) - m
        orders = [pre0 + rng.sample(pre1 + common, t + n),
                  pre1 + rng.sample(pre0 + common, t + n)]
        ref = []
        spell = [seed(0 if i < 2 * t else rng.choice([1, 1, 2, 7, 14, 15, 17]),
                      rng.randrange(256), ref) for i in range(len(widths))]
        arena, handles = ref.copy(), [x[0] for x in spell]
        capacity = len(arena) + rng.choice([0, 1, 2, 4, 20, 100])
        while True:
            check_cut(orders, widths, m, left)
            assert ref == arena and handles == [x[0] for x in spell]
            if left == 0:
                counts['done'] += 1
                break
            if len(arena) == capacity:
                capacity += rng.choice((1, 2, 12))
                counts['growth'] += 1
                continue
            x, y = (order[-1] for order in orders)
            if widths[x] == widths[y]:
                left -= widths[x]
                if x == y:
                    for order in orders:
                        order.pop()
                else:
                    z, rec = reference(spell[x], spell[y], len(ref))
                    if rec is not None:
                        ref.append(rec)
                    spell[x] = z
                    handles[x] = Fixed(handles[x], 1, arena).join(handles[y], arena)
                    orders[0].pop()
                    orders[0][orders[0].index(y)] = x
                    orders[1].pop()
                counts['scalar_boundaries'] += 1
                continue
            side = int(widths[x] > widths[y])
            w = x if side else y
            a = W = widths[w]
            S = capacity - len(arena)
            fixed = Fixed(handles[w], side, arena)
            active = orders[side]
            ref_order = active.copy()
            ref_left = left
            idx = len(active)
            j = active.index(w)
            floor = 0 if not fixed.h else max(0, W - S)
            counts['whole_cert' if floor < 2 else 'partial_cert'] += 1
            while idx > j + 1:
                d = active[idx - 1]
                b = widths[d]
                if a <= b:
                    break
                if a <= floor:
                    # An exhausted certificate may still have real room.
                    S = capacity - len(arena)
                    if not S:
                        break
                    floor = max(0, a - S)
                    counts['renewed'] += 1
                assert len(arena) < capacity
                assert ref_order[-1] == d and widths[w] == a
                assert b <= ref_left
                xy = (spell[w], spell[d]) if side else (spell[d], spell[w])
                z, rec = reference(*xy, len(ref))
                if rec is not None:
                    ref.append(rec)
                spell[d] = z
                ref_left -= b
                widths[w] -= b
                ref_order.pop()
                ref_order.insert(ref_order.index(w) + 1, d)
                if fixed.h:
                    handles[d] = fixed.join(handles[d], arena)
                a -= b
                idx -= 1
                assert a == widths[w] and 0 < a <= ref_left
                assert ref_left == left - (W - a)
                assert ref == arena and handles[d] == z[0]
                counts['strict_steps'] += 1
            assert idx < len(active)
            new = active[:j + 1] + active[idx:] + active[j + 1:idx]
            assert new == ref_order
            orders[side] = new
            left -= W - a
            assert left == ref_left and left > 0
            if capacity == len(arena):
                reason = 'room'
            elif idx == j + 1:
                assert active == new
                reason = 'full_turn'
            elif a == widths[new[-1]]:
                reason = 'tie'
            else:
                assert a < widths[new[-1]]
                reason = 'reverse'
            counts['exit_' + reason] += 1


def census():
    from pathlib import Path
    receipt = Path(__file__).resolve().parent.parent / 'endpoint_phase_census' / 'results.txt'
    raw = receipt.read_text().split('histogram k = 1..62, >=63:')[1].split('|')[0]
    hist = [int(i) for i in raw.split()]
    assert len(hist) == 62
    S = sum(i * v for i, v in enumerate(hist, 1)) + 121149
    P = sum(hist) + 1299
    assert (S, P) == (1682098, 657825)
    for first in (1, 2, 3, 4, 8):
        hits = P - sum(hist[:first - 1])
        cuts = S - sum(i * v for i, v in enumerate(hist[:first - 1], 1))
        yield dict(min_length=first, entries=hits, steps=cuts,
                   avoidable_commits=cuts - hits)


if __name__ == '__main__':
    join_tests()
    phase_tests()
    print(json.dumps(dict(checks=dict(sorted(counts.items())), census=list(census())),
                     indent=2))
