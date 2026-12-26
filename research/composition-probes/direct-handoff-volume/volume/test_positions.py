#!/usr/bin/env python3
"""Brute force every enclosed chain on the small schedules without using the window bound."""

from itertools import combinations, product

from positions import chain, enclosed
from test_gates import schedules


def brute(jobs, i, prices, width):
    """Extract from all jobs and enumerate every subset of contained jobs."""
    a, b = jobs[i].assigned, jobs[i].published
    all_jobs = []
    for k, j in enumerate(jobs):
        all_jobs.append((j.assigned, j.published, k, 0, j.planner))
        all_jobs.append((j.pickup, j.returned, k, 1, j.finisher))
    options = sorted(z for z in all_jobs if a < z[0] < z[1] < b)
    work = enclosed(jobs, i, width)
    assert sorted(work) == options
    if not options:
        return 0

    def feasible(c):
        return all(x[1] < y[0] for x, y in zip(c, c[1:]))

    best = max(
        sum(prices[k][t] for _, _, k, t, _ in c)
        for n in range(len(options) + 1)
        for c in combinations(options, n)
        if feasible(c)
    )
    assert chain(work, prices) == best
    return 1


def main():
    """Use asymmetric weights, including differently priced plans and finishes."""
    ncase = nplan = chains = 0
    for n, d in product(range(1, 4), repeat=2):
        for w in sorted({1, 2, 4 * d}):
            prices = [(2 + i, 13 - i * 4) for i in range(n)]
            for jobs in schedules(n, d, w):
                ncase += 1
                nplan += n
                chains += sum(brute(jobs, i, prices, w) for i in range(n))
    assert ncase == 20001 and 0 < chains < nplan
    print("schedules", ncase, "plans", nplan, "nonempty", chains)


if __name__ == "__main__":
    assert __debug__
    main()
