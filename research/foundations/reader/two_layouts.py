"""Upper-bound discrepancy of one reader layout by a certified finite recursion."""

import csv, sys


def solve(arr, limit):
    # all signed sums in [-limit,limit] reachable without leaving the window
    states = {1 << limit: 0}
    mask = (1 << (2 * limit + 1)) - 1
    peak = 0
    for step, t in enumerate(arr):
        assert 0 < t <= limit
        after = {}
        for x, c in states.items():
            for v in range(t + 1):
                a = ((x << v) | (x >> v)) & mask
                assert a
                z = c + ((t ^ v) & 1)
                if z < after.get(a, 10**9):
                    after[a] = z
        states = {}
        for a, z in sorted(after.items(), key=lambda p: (p[1], p[0].bit_count())):
            if all(prev & a != prev for prev in states):
                states[a] = z
        peak = max(peak, len(states))

    def gap(a):
        right = a >> limit
        return (right & -right).bit_length() - 1

    return max((3 * gap(a) - c, gap(a), c) for a, c in states.items()), peak


if __name__ == "__main__":
    t = sorted(
        (int(row["t"]) for row in csv.DictReader(open(sys.argv[1]))), reverse=True
    )
    for n in (26, 30, 32, 39, 52):
        result, peak = solve(t, n)
        print(n, *result, peak, flush=True)
        if result[0] <= 31:
            break
