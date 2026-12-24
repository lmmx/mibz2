"""Optimal overlay selection for an already flattened emission tape.

Fragment prices may have arbitrary slopes and setup charges in a bounded
number of length bins, separately for each tape entry. All intervals are
half open. A retained base event is charged once per contiguous fragment.
The oracle enumerates optional-overlay subsets and prices the resulting plan.
"""
from collections import deque
from itertools import pairwise
from random import Random


def optimum(cells, overlays):
    """Each cell is (end, bins), and an overlay is (start, end, price)."""
    n = cells[-1][0]
    inf = float("inf")
    jumps = {start: (end, price) for start, end, price in overlays}
    positions = sorted({0, n, *[e for e, _ in cells],
                        *[p for a, b, _ in overlays for p in (a, b)]})
    boundaries = {p: i for i, p in enumerate(positions)}
    closed = [inf] * len(positions)
    closed[0] = 0
    start_ix = 0

    for end, bins in cells:
        end_ix = boundaries[end]
        queues = [deque() for _ in bins]
        next_ix = [start_ix] * len(bins)
        for i in range(start_ix, end_ix + 1):
            pos = positions[i]
            best = closed[i]  # May have an overlay ending exactly here.
            for j, (lo, hi, slope, setup) in enumerate(bins):
                q = queues[j]
                k = next_ix[j]
                while k < i and positions[k] <= pos - lo:
                    if closed[k] < inf:
                        score = closed[k] - slope * positions[k]
                        while q and q[-1][1] >= score:
                            q.pop()
                        q.append((positions[k], score))
                    k += 1
                next_ix[j] = k
                while q and q[0][0] < pos - hi:
                    q.popleft()
                if q:
                    best = min(best, slope * pos + setup + q[0][1])
            if pos in jumps:
                dest, price = jumps[pos]
                dest_ix = boundaries[dest]
                closed[dest_ix] = min(closed[dest_ix], best + price)
            if i == end_ix:
                closed[i] = best
        start_ix = end_ix
    return closed[-1]


def oracle(cells, overlays):
    best = float("inf")
    for mask in range(1 << len(overlays)):
        used = [x for i, x in enumerate(overlays) if mask & (1 << i)]
        total = sum(price for _, _, price in used)
        left = 0
        for right, bins in cells:
            cursor = left

            def price(width):
                if not width:
                    return 0
                return next(slope * width + setup for lo, hi, slope, setup in bins
                            if lo <= width <= hi)

            for a, b, _ in used:
                if a < right and b > left:
                    if a > cursor:
                        total += price(a - cursor)
                    cursor = max(cursor, min(right, b))
            total += price(right - cursor)
            left = right
        best = min(best, total)
    return best


def test():
    rng = Random(4317)
    cases = alternatives = 0
    for _ in range(1200):
        n = rng.randint(1, 36)
        ends = sorted([*rng.sample(range(1, n), rng.randrange(min(6, n))), n])
        cells = []
        for end in ends:
            cuts = sorted({1, n + 1, *rng.sample(range(2, n + 1), rng.randrange(min(5, n)))})
            bins = [(lo, hi - 1, rng.randrange(6), rng.randrange(12))
                    for lo, hi in pairwise(cuts)]
            cells.append((end, bins))
        overlays = []
        i = 0
        while i < n:
            if len(overlays) < 10 and rng.randrange(3):
                j = min(i + rng.randint(1, 6), n)
                overlays.append((i, j, rng.randrange(19)))
                i = j
            else:
                i += 1
        assert optimum(cells, overlays) == oracle(cells, overlays), (cells, overlays)
        cases += 1
        alternatives += 1 << len(overlays)
    print(f"{cases:,} plans and {alternatives:,} overlay subsets; all optima agree")


if __name__ == "__main__":
    test()
