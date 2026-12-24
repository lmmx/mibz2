"""Minimum spelled bytes for an overlap-allowing local copy profile.

A chart (s,t,E) specifies LPF(p)=max(0,E-p) at all starts s <= p < t.
The input is in text order, includes the whole text, and has E <= n.
The compressed solver stores O(L) values per chart. A direct DP is included
as an independent test oracle. Run with Python 3 and no dependencies.
"""

from bisect import bisect_right
from random import Random


class RangeMin:
    def __init__(self, size, infinity):
        self.cap = 1 << (size - 1).bit_length()
        self.values = [infinity] * (2 * self.cap)
        self.infinity = infinity

    def put(self, i, value):
        p = self.cap + i
        self.values[p] = value
        while p > 1:
            p //= 2
            self.values[p] = min(self.values[2 * p : 2 * p + 2])

    def query(self, lo, hi):
        """Minimum on the half-open range [lo,hi)."""
        lo += self.cap
        hi += self.cap
        best = self.infinity
        while lo < hi:
            if lo % 2:
                best = min(best, self.values[lo])
                lo += 1
            if hi % 2:
                hi -= 1
                best = min(best, self.values[hi])
            lo //= 2
            hi //= 2
        return best


class SolvedChart:
    """Zero or more constant entries, then a linear tail or a short explicit one."""

    def __init__(self, start, end, cut, plateau, end_cost, tail=None):
        self.start = start
        self.end = end
        self.cut = cut
        self.plateau = plateau
        self.end_cost = end_cost
        self.tail = tail

    def at(self, p):
        if p < self.cut:
            return self.plateau
        if self.tail is None:
            return self.end_cost + self.end - p
        return self.tail[p - self.cut]

    def minimum(self, lo, hi):
        """Minimum on a nonempty inclusive subrange."""
        if hi < self.cut:
            return self.plateau
        if self.tail is None:
            result = self.at(hi)
        else:
            a = max(self.cut, lo) - self.cut
            b = hi - self.cut + 1
            result = min(self.tail[a:b])
        return min(self.plateau, result) if lo < self.cut else result


def solve(charts, threshold):
    """Return a compressed suffix DP, with O(m(L+log(m+1))) work."""
    n = charts[-1][1]
    count = len(charts)
    starts = [s for s, _, _ in charts] + [n]
    solved = [None] * (count + 1)
    infinity = n + 1
    tree = RangeMin(count + 1, infinity)
    solved[count] = SolvedChart(n, n + 1, n + 1, 0, 0)
    tree.put(count, 0)
    # First L values of the already solved suffix, clipped at the text end.
    next_head = [0]

    def minimum(lo, hi):
        if lo > hi:
            return infinity
        a = bisect_right(starts, lo) - 1
        b = bisect_right(starts, hi) - 1
        if a == b:
            return solved[a].minimum(lo, hi)
        return min(
            solved[a].minimum(lo, starts[a + 1] - 1),
            tree.query(a + 1, b),
            solved[b].minimum(starts[b], hi),
        )

    for index in reversed(range(count)):
        s, t, E = charts[index]
        at_end = next_head[0]
        if E < t:
            cut = min(t, max(s, E - threshold + 1))
            chart = SolvedChart(s, t, cut, t - E + at_end, at_end)
        else:
            # The only unrestricted range query needed for this chart.
            far = minimum(t + threshold - 1, E)
            nearby = next_head[: min(threshold - 1, E - t + 1)]
            by_lower_endpoint = [infinity] * len(nearby) + [far]
            for j in reversed(range(len(nearby))):
                by_lower_endpoint[j] = min(nearby[j], by_lower_endpoint[j + 1])
            cut = max(s, t - threshold + 1)
            tail = []
            for p in range(cut, t):
                spell = t - p + at_end
                lower = p + threshold
                score = spell
                if lower <= E:
                    score = min(score, by_lower_endpoint[lower - t])
                tail.append(score)
            chart = SolvedChart(s, t, cut, by_lower_endpoint[0], at_end, tail)
        solved[index] = chart
        tree.put(index, chart.minimum(s, t - 1))
        next_head = [
            chart.at(p) if p < t else next_head[p - t] for p in range(s, min(n + 1, s + threshold))
        ]
    return solved


def direct(charts, threshold):
    n = charts[-1][1]
    dp = [0] * (n + 1)
    for s, t, E in reversed(charts):
        for p in reversed(range(s, t)):
            best = 1 + dp[p + 1]
            for j in range(p + threshold, E + 1):
                best = min(best, dp[j])
            dp[p] = best
    return dp


def check():
    rng = Random(20261208)
    cases = states = 0
    for _ in range(1200):
        n = rng.randint(1, 100)
        cuts = [0] + sorted(rng.sample(range(1, n), rng.randrange(min(n, 15)))) + [n]
        charts = [(s, t, rng.randrange(s, n + 1)) for s, t in zip(cuts, cuts[1:])]
        for threshold in (1, 2, 3, 4, 8, 16):
            solved = solve(charts, threshold)
            oracle = direct(charts, threshold)
            for (s, t, _), chart in zip(charts, solved):
                assert [chart.at(p) for p in range(s, t)] == oracle[s:t]
            cases += 1
            states += n
    print(f"{cases} chart/threshold cases, {states} DP entries, no mismatches")


if __name__ == "__main__":
    check()
