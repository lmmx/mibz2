"""Exact byte-boundary queries over weighted translation-band permutations.

The tables hold lengths, never composed word payloads. Original labels remain
external and are needed to consume the returned (row, begin, end) descriptors.
"""

from bisect import bisect_right
from dataclasses import dataclass


def natural(value):
    return type(value) is int and value >= 0


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    delta: int
    weight: int


def validate(bands, n):
    if not natural(n) or n == 0 or not bands:
        raise ValueError("nonempty permutation required")
    cursor = 0
    for b in bands:
        if (type(b.lo) is not int or type(b.hi) is not int
                or type(b.delta) is not int or not natural(b.weight)
                or b.lo != cursor or not b.lo < b.hi <= n):
            raise ValueError("invalid source cover or weight")
        cursor = b.hi
    if cursor != n:
        raise ValueError("incomplete source cover")
    cursor = 0
    for lo, hi in sorted((b.lo + b.delta, b.hi + b.delta) for b in bands):
        if lo != cursor or not lo < hi <= n:
            raise ValueError("invalid image cover")
        cursor = hi
    if cursor != n:
        raise ValueError("incomplete image cover")


def coalesce(bands):
    result = []
    for b in bands:
        if (result and result[-1].hi == b.lo
                and (result[-1].delta, result[-1].weight) == (b.delta, b.weight)):
            previous = result.pop()
            result.append(Band(previous.lo, b.hi, b.delta, b.weight))
        else:
            result.append(b)
    return tuple(result)


def compose(first, second, n):
    """Weighted second(first(x)), using sorted image/source intersections."""
    validate(first, n)
    validate(second, n)
    buckets = [[] for _ in first]
    j = 0
    for lo, hi, i in sorted((b.lo + b.delta, b.hi + b.delta, i)
                            for i, b in enumerate(first)):
        b = first[i]
        cursor = lo
        while cursor < hi:
            c = second[j]
            end = min(hi, c.hi)
            buckets[i].append(Band(cursor - b.delta, end - b.delta,
                                   b.delta + c.delta, b.weight + c.weight))
            cursor = end
            if cursor == c.hi:
                j += 1
    result = coalesce(b for bucket in buckets for b in bucket)
    validate(result, n)
    if len(result) > min(n, len(first) + len(second) - 1):
        raise AssertionError("common refinement bound")
    return result


def from_rows(permutation, weights):
    """Dense fixture adapter, not part of the band-space construction."""
    if len(permutation) != len(weights):
        raise ValueError("size mismatch")
    if any(type(p) is not int for p in permutation):
        raise ValueError("integer destinations required")
    result = coalesce(Band(i, i + 1, p - i, w)
                      for i, (p, w) in enumerate(zip(permutation, weights)))
    validate(result, len(permutation))
    return result


@dataclass(frozen=True)
class Location:
    visits: int
    row: int
    offset: int


class Locator:
    def __init__(self, bands, n, max_visits):
        validate(bands, n)
        if not natural(max_visits):
            raise ValueError("nonnegative visit horizon required")
        self.n = n
        self.max_visits = max_visits
        self.tables = [coalesce(bands)]
        for _ in range(1, max_visits.bit_length()):
            self.tables.append(compose(self.tables[-1], self.tables[-1], n))
        self.starts = [tuple(b.lo for b in table) for table in self.tables]
        self.lookups = 0

    def _query(self, level, row):
        self.lookups += 1
        table = self.tables[level]
        return table[bisect_right(self.starts[level], row) - 1]

    def _check(self, row, visits):
        if not natural(row) or row >= self.n:
            raise ValueError("invalid original row")
        if not natural(visits) or visits > self.max_visits:
            raise ValueError("visit horizon outside constructed range")

    def advance(self, row, visits):
        self._check(row, visits)
        weight = 0
        for level in range(visits.bit_length() - 1, -1, -1):
            if visits & (1 << level):
                band = self._query(level, row)
                weight += band.weight
                row += band.delta
        return row, weight

    def locate(self, row, visits, offset):
        """Rightmost prefix boundary; total offset gives exact visit endpoint."""
        end, total = self.advance(row, visits)
        if not natural(offset) or offset > total:
            raise ValueError("byte offset outside finite emitted trace")
        if offset == total:
            return Location(visits, end, 0)
        consumed = 0
        for level in range(visits.bit_length() - 1, -1, -1):
            width = 1 << level
            if consumed + width <= visits:
                band = self._query(level, row)
                if band.weight <= offset:
                    consumed += width
                    row += band.delta
                    offset -= band.weight
        # An interior output offset ends in a nonempty original label.
        if not 0 <= offset < self._query(0, row).weight:
            raise AssertionError("interior locator must land in a positive label")
        return Location(consumed, row, offset)

    def chunks(self, row, visits, begin, end):
        """Yield external base-word slices, skipping zero-weight runs by queries.

        This is lazy: it retains no decoded transcript or list of all fragments.
        Each fragment requires a fresh locator query, charging logarithmic work.
        """
        _, total = self.advance(row, visits)
        if (not natural(begin) or not natural(end)
                or not 0 <= begin <= end <= total):
            raise ValueError("invalid byte interval")
        while begin < end:
            at = self.locate(row, visits, begin)
            weight = self._query(0, at.row).weight
            count = min(end - begin, weight - at.offset)
            yield at.row, at.offset, at.offset + count
            begin += count
