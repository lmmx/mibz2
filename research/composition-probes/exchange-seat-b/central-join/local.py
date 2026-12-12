"""Compile locally affine split words, and carry original ordinals through a scan of the tree."""

from pathlib import Path
import sys

SEAT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(SEAT / "prepared-transport"))
from ranks import Bits


def groups_of_pairs(bits):
    bits = iter(bits)
    for first in bits:
        yield first, next(bits)


def sorted_pairs(bits):
    for a, b in groups_of_pairs(bits):
        yield a & b
        yield a | b


def reference(bits, sorted_reference):
    return sorted_pairs(bits) if sorted_reference else bits


def linear_word(constant, slope, t):
    return constant ^ ((slope & t).bit_count() & 1)


class Local:
    def __init__(self, b):
        self.b = b
        self.m = 1 << b
        self.base = []
        size = 0
        for r in range(b):
            self.base.append(size)
            size += (1 << r) * (b - r + 1)
        self.table = Bits(size)

    def learn(self, r, a, bits):
        j = self.b - r
        bits = iter(bits)
        constant = next(bits)
        slope = 0
        for t, bit in enumerate(bits, 1):
            if t & (t - 1) == 0:
                slope |= (constant ^ bit) << (t.bit_length() - 1)
            elif bit != linear_word(constant, slope, t):
                raise ValueError("the prepared reference contains a non-affine node")
        if not slope:
            raise ValueError("the physical permutation word must split evenly")
        self.table.put(self.base[r] + a * (j + 1), j + 1, 2*slope + constant)

    def learn_packed(self, r, a, words, word_bits):
        """Check one word at a time. word_bits is a power of two."""
        j = self.b-r
        w = min(1 << j, word_bits)
        low = w.bit_length()-1
        words = iter(words)
        template = next(words)
        constant = template & 1
        slope = 0
        formed = constant
        for k in range(low):
            step = 1 << k
            change = ((template >> step) & 1) ^ constant
            slope |= change << k
            formed |= (formed ^ (((1 << step)-1) if change else 0)) << step
        if template != formed:
            raise ValueError("the first packed word is non-affine")
        all_bits = (1 << w)-1
        high_prefix = [0]
        previous = 0
        for i, word in enumerate(words,1):
            change = (word & 1) ^ constant
            if i & (i-1) == 0:
                k = i.bit_length()-1
                slope |= change << (low+k)
                high_prefix.append(high_prefix[-1] ^ change)
            else:
                toggled = (i & -i).bit_length()
                if change != previous ^ high_prefix[toggled]:
                    raise ValueError("the packed-word signs are non-affine")
            if word != (template ^ (all_bits if change else 0)):
                raise ValueError("a packed word differs from both affine templates")
            previous = change
        if not slope:
            raise ValueError("the physical permutation word must split evenly")
        self.table.put(self.base[r]+a*(j+1), j+1, 2*slope+constant)

    def row(self, r, a):
        width = self.b - r + 1
        data = self.table.get(self.base[r] + a * width, width)
        return data & 1, data >> 1

    def step(self, chart, r, a):
        """Two child charts share the same linear columns."""
        offset, columns = chart
        constant, slope = self.row(r, a)
        pivot = (slope & -slope).bit_length() - 1
        direction = columns[pivot]
        new_cols = tuple(
            col ^ (direction if (slope >> k) & 1 else 0)
            for k, col in enumerate(columns) if k != pivot
        )
        first = offset ^ (direction if constant else 0)
        return (first, new_cols), (first ^ direction, new_cols)

    def root(self):
        return 0, tuple(1 << j for j in range(self.b))

    def chart(self, r, a):
        cur = self.root()
        for depth in range(r):
            cur = self.step(cur, depth, a % (1 << depth))[(a >> depth) & 1]
        return cur

    def leaves(self):
        stack = [(0, 0, self.root())]
        while stack:
            r, a, chart = stack.pop()
            if r == self.b:
                yield a, chart[0]  # output label, original input ordinal
                continue
            left, right = self.step(chart, r, a)
            stack.append((r+1, a+(1 << r), right))
            stack.append((r+1, a, left))


def original(chart, t):
    value, columns = chart
    while t:
        low = t & -t
        value ^= columns[low.bit_length()-1]
        t ^= low
    return value
