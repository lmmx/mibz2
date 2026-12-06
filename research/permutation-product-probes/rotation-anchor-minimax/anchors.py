"""Exact anchor placement for a unit cyclic rotation; no row enumeration."""

from bisect import bisect_right
from collections import Counter
from dataclasses import dataclass


def integer(value, name, low=1):
    if type(value) is not int or value < low:
        raise ValueError(f"{name} must be an integer >= {low}")
    return value


def parameters(n, m, c=None):
    integer(n, "n")
    integer(m, "m")
    if m > n:
        raise ValueError("too many anchors")
    if c is not None:
        integer(c, "c")
        limit = 1 if m == n else min(m, n - m)
        if c > limit:
            raise ValueError("infeasible cyclic component count")


@dataclass(frozen=True)
class AnchorSet:
    n: int
    intervals: tuple

    def __post_init__(self):
        integer(self.n, "n")
        if type(self.intervals) is not tuple or not self.intervals:
            raise ValueError("nonempty immutable intervals required")
        last = -1
        for interval in self.intervals:
            if type(interval) is not tuple or len(interval) != 2:
                raise ValueError("interval must be a pair")
            lo, hi = interval
            integer(lo, "lo", 0)
            integer(hi, "hi", 1)
            if not last < lo < hi <= self.n:
                raise ValueError("sorted disjoint maximal intervals required")
            last = hi
        object.__setattr__(self, "starts", tuple(lo for lo, _ in self.intervals))

    @property
    def m(self):
        return sum(hi - lo for lo, hi in self.intervals)

    def histogram(self):
        """Return-time multiplicities, charging O(number of intervals) work."""
        gaps = [
            (self.intervals[(i + 1) % len(self.intervals)][0] - hi) % self.n
            for i, (_, hi) in enumerate(self.intervals)
        ]
        positive = [gap for gap in gaps if gap]
        result = Counter({1: self.m - len(positive)})
        result.update(gap + 1 for gap in positive)
        return dict(sorted((length, count) for length, count in result.items() if count))

    @property
    def components(self):
        if self.m == self.n:
            return 1
        wraps = self.intervals[0][0] == 0 and self.intervals[-1][1] == self.n
        return len(self.intervals) - int(wraps)

    def next_return(self, row):
        """Original destination and positive steps; O(log interval count)."""
        integer(row, "row", 0)
        i = bisect_right(self.starts, row) - 1
        if i < 0 or row >= self.intervals[i][1]:
            raise ValueError("row is not an anchor")
        if row + 1 < self.intervals[i][1]:
            return row + 1, 1
        target = self.intervals[(i + 1) % len(self.intervals)][0]
        return target, (target - row) % self.n or self.n


def optimum(n, m, c):
    """Min maximum and min squared sum; max maximum at the same n,m,c."""
    parameters(n, m, c)
    if m == n:
        return {"min_max": 1, "min_square_sum": n, "max_max": 1}
    q, r = divmod(n - m, c)
    return {
        "min_max": q + 1 + int(r != 0),
        "min_square_sum": m - c + (c - r) * (q + 1) ** 2 + r * (q + 2) ** 2,
        "max_max": n - m - c + 2,
    }


def construct(n, m, c, *, skew=False):
    """Place c anchor runs and balanced (or extremally skew) positive gaps."""
    parameters(n, m, c)
    if type(skew) is not bool:
        raise ValueError("Boolean skew required")
    if m == n:
        return AnchorSet(n, ((0, n),))
    q, r = divmod(n - m, c)
    intervals = []
    cursor = 0
    for i in range(c):
        run = m - c + 1 if i == 0 else 1
        intervals.append((cursor, cursor + run))
        gap = (n - m - c + 1 if i == 0 else 1) if skew else q + int(i < r)
        cursor += run + gap
    assert cursor == n
    return AnchorSet(n, tuple(intervals))


def minimum_components(n, m, horizon):
    """Minimum cyclic components meeting the horizon, or None if impossible."""
    parameters(n, m)
    integer(horizon, "horizon")
    if n == m:
        return 1
    if horizon == 1:
        return None
    needed = (n - m + horizon - 2) // (horizon - 1)
    return needed if needed <= min(m, n - m) else None
