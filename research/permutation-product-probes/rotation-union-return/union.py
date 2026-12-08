"""Exact rotation returns onto canonical disconnected anchors.

Floor-sum/count/max kernels copied unchanged from the pinned source in
registration.md; union construction, entry and consumer are the new operation.
"""
from bisect import bisect_right
from dataclasses import dataclass
from math import gcd

def natural(value, name, minimum=0):
    if type(value) is not int or value < minimum:
        raise ValueError(f"{name} must be an integer >= {minimum}")


@dataclass
class Work:
    floor_calls: int = 0
    euclid_rounds: int = 0
    hit_queries: int = 0
    boundary_queries: int = 0


def floor_sum(count, modulus, slope, intercept, work=None):
    """Sum floor((slope*i + intercept)/modulus), 0 <= i < count.

    Euclidean reduction with nonnegative arbitrary-precision integer inputs.
    """
    natural(count, "count")
    natural(modulus, "modulus", 1)
    natural(slope, "slope")
    natural(intercept, "intercept")
    if work is not None:
        work.floor_calls += 1
    total = 0
    while True:
        if work is not None:
            work.euclid_rounds += 1
        quotient, slope = divmod(slope, modulus)
        total += count * (count - 1) // 2 * quotient
        quotient, intercept = divmod(intercept, modulus)
        total += count * quotient
        top = slope * count + intercept
        if top < modulus:
            return total
        count, intercept = divmod(top, modulus)
        modulus, slope = slope, modulus


def count_below(count, modulus, slope, intercept, threshold, work=None):
    """Count residues (intercept+i*slope) mod modulus < threshold."""
    natural(threshold, "threshold")
    natural(modulus, "modulus", 1)
    if threshold > modulus:
        raise ValueError("threshold exceeds modulus")
    upper = floor_sum(count, modulus, slope, intercept + modulus - threshold, work)
    lower = floor_sum(count, modulus, slope, intercept, work)
    return count - (upper - lower)


def maximum_residue(count, n, d, intercept, work):
    """Maximum of a nonempty modular progression using threshold counts."""
    if count < 1:
        raise ValueError("maximum needs a nonempty progression")
    left, right = 0, n
    while left + 1 < right:
        middle = (left + right) // 2
        work.boundary_queries += 1
        if count_below(count, n, d, intercept, middle, work) == count:
            right = middle
        else:
            left = middle
    return left


@dataclass(frozen=True)
class Band:
    lo: int
    hi: int
    shift: int
    steps: int


def component(intervals, row):
    i = bisect_right(intervals, row, key=lambda pair: pair[0]) - 1
    return i if i >= 0 and row < intervals[i][1] else None


def hits(count, n, d, row, intervals, work):
    return sum(count_below(count, n, d, row + d, hi, work)
               - count_below(count, n, d, row + d, lo, work)
               for lo, hi in intervals)


def first_hit(n, d, row, intervals, period, work):
    """Positive hit; caller proves the orbit meets the anchor union."""
    left, right = 1, period
    while left < right:
        middle = (left + right) // 2
        work.hit_queries += 1
        if hits(middle, n, d, row, intervals, work):
            right = middle
        else:
            left = middle + 1
    return left


@dataclass(frozen=True)
class Product:
    n: int
    d: int
    intervals: tuple[tuple[int, int], ...]
    word: bytes
    bands: tuple[Band, ...]

    def lookup(self, row):
        natural(row, 'row')
        i = bisect_right(self.bands, row, key=lambda b: b.lo) - 1
        if i < 0 or row >= self.bands[i].hi:
            raise ValueError('row is not an anchor')
        return self.bands[i]

    def entry(self, row, work=None):
        """(destination, base steps), or None when this cycle misses A."""
        natural(row, 'row')
        if row >= self.n:
            raise ValueError('row outside permutation')
        if component(self.intervals, row) is not None:
            return row, 0
        g = gcd(self.n, self.d)
        if not any(lo + (row - lo) % g < hi for lo, hi in self.intervals):
            return None
        work = work if work is not None else Work()
        k = first_hit(self.n, self.d, row, self.intervals, self.n // g, work)
        return (row + k * self.d) % self.n, k

    def walk(self, row, steps):
        """Consume base visits from an anchor, including a partial final band."""
        natural(steps, 'steps')
        self.lookup(row)
        remaining = steps
        out = bytearray()
        while remaining:
            band = self.lookup(row)
            used = min(remaining, band.steps)
            out.extend(self.word * used)
            row = (row + used * self.d) % self.n
            remaining -= used
        return row, bytes(out)


def construct(n, d, intervals, word=b'x', work=None):
    natural(n, 'n', 1)
    natural(d, 'd')
    if d >= n or type(word) is not bytes:
        raise ValueError('invalid rotation or label')
    if type(intervals) not in (tuple, list) or not intervals:
        raise ValueError('nonempty canonical interval list required')
    canonical = []
    last_hi = -1
    for pair in intervals:
        if type(pair) not in (tuple, list) or len(pair) != 2:
            raise ValueError('interval must have two endpoints')
        lo, hi = pair
        natural(lo, 'lo')
        natural(hi, 'hi', 1)
        if not last_hi < lo < hi <= n:
            raise ValueError('intervals must be ordered, nonadjacent and nonempty')
        canonical.append((lo, hi))
        last_hi = hi
    anchors = tuple(canonical)
    work = work if work is not None else Work()
    period = n // gcd(n, d)
    bands = []
    for lo, hi in anchors:
        x = lo
        while x < hi:
            k = first_hit(n, d, x, anchors, period, work)
            y = (x + k * d) % n
            j = component(anchors, y)
            if j is None:
                raise AssertionError('first return failed')
            width = min(hi - x, anchors[j][1] - y)
            if k > 1:
                for start, _ in anchors:
                    top = maximum_residue(k - 1, n, d, (x + d - start) % n, work)
                    width = min(width, n - top)
            if width < 1:
                raise AssertionError('nonpositive clearance')
            bands.append(Band(x, x + width, y - x, k))
            x += width
    return Product(n, d, anchors, word, tuple(bands))
