#!/usr/bin/env python3
"""Independent interval assignment enumeration for the finisher-retention limit."""

from collections import Counter
from itertools import product
import random

from gates import Task
import locality as opt
from test_gates import schedules


def brute(jobs, d, mass):
    """Enumerate assignments by exact pairwise interval checks and first occurrence."""
    available = [4 * len(jobs)] * d
    calendar = [[] for _ in range(d)]
    for j in jobs:
        available[j.planner] = min(available[j.planner], j.assigned)
        available[j.finisher] = min(available[j.finisher], j.pickup)
        calendar[j.planner].append((j.assigned, j.published))

    def visit(i):
        if i == len(jobs):
            return 0, 1
        j = jobs[i]
        best = -1
        total = 0
        for w, active in enumerate(calendar):
            if available[w] > j.pickup or any(x < j.returned and y > j.pickup for x, y in active):
                continue
            active.append((j.pickup, j.returned))
            v, m = visit(i + 1)
            active.pop()
            if m:
                best = max(best, v + int(w == j.planner) * mass[i])
                total += m
        return best, total

    return visit(0)


def random_case(r, n, d, window):
    """Generate another valid order with independent job and worker choices."""
    entries = [[-1] * 6 for _ in range(n)]
    busy = [None] * d
    issued = front = 0
    pending = set()
    for e in range(4 * n):
        can_start = front in pending or (issued < n and issued - front < window)
        w = r.choice([w for w, i in enumerate(busy) if i is not None or can_start])
        if busy[w] is not None:
            i = busy[w]
            if entries[i][2] < 0:
                entries[i][2] = e
                pending.add(i)
            else:
                entries[i][5] = e
            busy[w] = None
        elif front in pending:
            busy[w] = front
            entries[front][3:5] = [e, w]
            pending.remove(front)
            front += 1
        else:
            busy[w] = issued
            entries[issued][0:2] = [e, w]
            issued += 1
    return [Task(*values) for values in entries]


def check(jobs, d, window, mass, counts):
    """Catch both loose independent bounds and conflicting simultaneous moves."""
    t, _ = opt.optimize(jobs, d, mass, window)
    expected, choices = brute(jobs, d, mass)
    assert choices > 0 and t["best"] == expected
    counts["cases"] += 1
    counts["assignments"] += choices
    counts["positive"] += t["best"] > t["local"]
    counts["lower_loose"] += t["best"] > t["lower"]
    counts["upper_loose"] += t["upper"] > t["best"]
    counts["both_loose"] += t["upper"] > t["best"] > t["lower"]
    counts["joint"] += t["search"] > 0
    counts["peak"] = max(counts["peak"], t["peak"])


def main():
    """All small cases and a reproducible grid with more active workers."""
    counts = Counter()
    for n, d in product(range(1, 4), repeat=2):
        for width in sorted({1, 2, 4 * d}):
            for jobs in schedules(n, d, width):
                check(jobs, d, width, [1 + 3 * i * i for i in range(n)], counts)
    assert counts["cases"] == 20001
    print("small", *counts.items())
    counts = Counter()
    r = random.Random(20261226)
    for k in range(1200):
        d = r.randrange(2, 6)
        n = r.randrange(4, 10)
        window = r.choice((1, 2, d, 4 * d))
        jobs = random_case(r, n, d, window)
        check(jobs, d, window, [r.randrange(0, 100) for _ in jobs], counts)
    print("random", *counts.items())
    assert counts["lower_loose"] and counts["upper_loose"] and counts["joint"]


if __name__ == "__main__":
    assert __debug__
    main()
