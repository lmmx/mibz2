"""Exact constant-labelled modular rotations; no dense orbit in construction."""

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


def first_hit(n, d, m, x, period, work):
    """First positive visit from x to [0,m); caller certifies reachability."""
    left, right = 1, period
    while left < right:
        middle = (left + right) // 2
        work.hit_queries += 1
        if count_below(middle, n, d, x + d, m, work):
            right = middle
        else:
            left = middle + 1
    return left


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


@dataclass(frozen=True)
class Entry:
    destination: int
    steps: int


@dataclass(frozen=True)
class Product:
    n: int
    d: int
    lo: int
    hi: int
    word: bytes
    bands: tuple[Band, ...]

    def lookup(self, row):
        natural(row, "row")
        if not self.lo <= row < self.hi:
            raise ValueError("row is outside anchor interval")
        index = bisect_right(self.bands, row, key=lambda b: b.lo) - 1
        return self.bands[index]

    def walk(self, row, steps):
        """Consume exactly steps base visits; returned bytes are explicitly paid.

        Start must be an anchor. A final partial shortcut uses the known rotation
        arithmetic. Empty labels still advance the requested number of base steps.
        """
        natural(steps, "steps")
        self.lookup(row)
        output = bytearray()
        remaining = steps
        while remaining:
            band = self.lookup(row)
            consumed = min(remaining, band.steps)
            output.extend(self.word * consumed)
            row = (row + consumed * self.d) % self.n
            remaining -= consumed
        return row, bytes(output)

    def entry(self, row, work=None):
        """First nonnegative anchor hit, or None for an anchor-free cycle."""
        natural(row, "row")
        if row >= self.n:
            raise ValueError("row exceeds domain")
        if self.lo <= row < self.hi:
            return Entry(row, 0)
        z = (row - self.lo) % self.n
        divisor = gcd(self.n, self.d)
        if z % divisor >= self.hi - self.lo:
            return None
        stats = work if work is not None else Work()
        steps = first_hit(self.n, self.d, self.hi - self.lo, z,
                          self.n // divisor, stats)
        return Entry((row + steps * self.d) % self.n, steps)


def construct(n, d, lo, hi, word=b"x", work=None):
    """Build maximal return bands in original coordinates, with repeat labels.

    Persistent representation: scalar rotation/anchor parameters, one literal
    word, and four integers per band. No base row or emitted word is materialized.
    """
    natural(n, "n", 1)
    natural(d, "d")
    natural(lo, "lo")
    natural(hi, "hi", 1)
    if not (d < n and lo < hi <= n) or type(word) is not bytes:
        raise ValueError("invalid rotation, interval, or byte word")
    stats = work if work is not None else Work()
    m = hi - lo
    period = n // gcd(n, d)
    x = 0
    bands = []
    while x < m:
        steps = first_hit(n, d, m, x, period, stats)
        y = (x + steps * d) % n
        clearance = n
        if steps > 1:
            clearance = n - maximum_residue(steps - 1, n, d, x + d, stats)
        width = min(m - x, m - y, clearance)
        if width <= 0:
            raise AssertionError("nonpositive certified interval width")
        bands.append(Band(lo + x, lo + x + width, y - x, steps))
        x += width
    return Product(n, d, lo, hi, word, tuple(bands))
