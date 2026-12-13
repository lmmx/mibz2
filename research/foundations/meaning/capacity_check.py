"""All interleavings of ordinary work and live tickets on a small slot clock."""

import itertools as it
from functools import lru_cache
from collections import Counter


def exhaustive(cost, clock, tickets):
    n = len(cost)

    # Process builder tasks (all stores, ending with any ticket)
    # interleaved with reader tasks at fixed slot boundaries.
    # A ticket delivered as the final operation before the observation
    # at the same boundary can bypass the buffer.
    @lru_cache(None)
    def go(i, j, elapsed):
        if j == n:
            return 0
        assert elapsed <= clock[j] and j <= i
        vals = [n + 1]
        if j < i:
            vals.append(go(i, j + 1, clock[j]))
        if i < n and elapsed + cost[i] <= clock[j]:
            live = sum(tickets[j : i + 1])
            finish = elapsed + cost[i]
            if j == i and finish == clock[j]:
                vals.append(go(i + 1, j + 1, finish))
            vals.append(max(live, go(i + 1, j, finish)))
        return min(vals)

    # Builder work may be split around a read. Enumerate possible *emission*
    # boundaries directly as a second method since go uses atomic tasks.
    def legal(i, end, peak):
        nonlocal best
        if peak >= best:
            return
        if i == n:
            best = peak
            return
        for b in range(end + cost[i], clock[i] + 1):
            now = sum(w for w, c in zip(tickets[: i + 1], clock[: i + 1]) if c > b)
            legal(i + 1, b, max(peak, now))

    best = n + 1
    legal(0, 0, 0)
    assert go(0, 0, 0) >= best
    return best


def answer(w, c, t):
    n = len(t)
    b = list(it.accumulate(w))
    d = [q + min(c[j] - b[j] for j in range(i, n)) for i, q in enumerate(b)]
    return max(sum(t[i] and d[i] < c[j] for i in range(j, n)) for j in range(n))


def main():
    peaks = Counter()
    for n in range(1, 6):
        for w in it.product((0, 1, 2), repeat=n):
            for c in it.combinations_with_replacement(range(5), n):
                if any(a > b for a, b in zip(it.accumulate(w), c)):
                    continue
                for t in it.product((0, 1), repeat=n):
                    z = answer(w, c, t)
                    assert exhaustive(w, c, t) == z, (w, c, t, z)
                    peaks[z] += 1
    print(
        "exact instances", sum(peaks.values()), "capacity counts", sorted(peaks.items())
    )


if __name__ == "__main__":
    main()
