"""An exact one-pass adaptive representation of the physical index-bit groups."""

from itertools import combinations
from math import comb

from coefficients import mul, terms


class Plane:
    def __init__(self, width, degree):
        self.width = width
        self.raw = None
        self.coefficients = 0
        self.degree_base = []
        size = 0
        for k in range(min(degree, width) + 1):
            self.degree_base.append(size)
            size += comb(width, k)
        self.polynomial_bits = size

    def slot(self, positions):
        """Colexicographic index within this degree, then the degree base."""
        return self.degree_base[len(positions)] + sum(
            comb(i, k) for k, i in enumerate(positions, 1)
        )

    def value(self, point):
        if self.raw is not None:
            return (self.raw[point >> 3] >> (point & 7)) & 1
        bits = tuple(terms(point))
        answer = 0
        for k in range(min(len(bits) + 1, len(self.degree_base))):
            for monomial in combinations(bits, k):
                answer ^= (self.coefficients >> self.slot(monomial)) & 1
        return answer

    def append(self, point, bit):
        if self.raw is None:
            residual = self.value(point) ^ bit
            if residual == 0:
                return
            if point.bit_count() < len(self.degree_base):
                self.coefficients |= 1 << self.slot(tuple(terms(point)))
                return
            # The preceding truth-table prefix is exactly our polynomial.
            recovered = bytearray(((1 << self.width) + 7) // 8)
            for earlier in range(point):
                recovered[earlier >> 3] |= self.value(earlier) << (earlier & 7)
            self.raw = recovered
            self.coefficients = 0
        self.raw[point >> 3] |= bit << (point & 7)

    def payload_bits(self):
        return 1 << self.width if self.raw is not None else self.polynomial_bits


class PlaneBank:
    def __init__(self, width, degree):
        self.bits = width
        self.planes = [Plane(width, degree) for _ in range(width)]
        self.cursor = [0] * width

    def absorb(self, depth, residue, group):
        pos = residue << (self.bits - depth)
        assert self.cursor[depth] == pos
        for bit in group:
            self.planes[depth].append(pos, bit)
            pos += 1
        self.cursor[depth] = pos

    def __call__(self, destination):
        """Starting at the root, rank incident bits to reach the source leaf."""
        ordinal = destination
        residue = 0
        for r, row in enumerate(self.planes):
            base = residue << (self.bits - r)
            bit = row.value(base + ordinal)
            ones = sum(row.value(base + k) for k in range(ordinal))
            ordinal = ones if bit else ordinal - ones
            residue |= bit << r
        return residue

    def complete(self):
        return all(pos == 1 << self.bits for pos in self.cursor)


def zero_checksum(model, maps):
    value = model.constant
    for i in range(model.m):
        current = i
        index_value = model.linear(0, i)
        for depth, mapping in enumerate(maps, 1):
            current = mapping(current)
            index_value ^= model.linear(depth, current)
        value ^= mul(model.weight(i), index_value)
    return value
