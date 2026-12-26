#!/usr/bin/env python3
"""Enumerate every legal worker coloring independently of the flow argument."""

from collections import Counter
from itertools import product

import paths as p
from test_gates import schedules


def brute(jobs, d, all_first):
    """Assign intervals in order. Track prior finish assignments on each worker."""
    events = p.gates.ordered(jobs)
    starts = [(k, i) for k, i, _ in events if k in (0, 2)]
    release = [0 if all_first else len(events)] * d
    for e, (_, _, w) in enumerate(events):
        release[w] = min(release[w], e)
    key = (
        tuple(starts),
        tuple(sorted(release)),
        tuple(x.returned for x in jobs),
        tuple(x.published for x in jobs),
    )
    ends = [-1] * d
    last = [None] * d
    owners = [None] * len(jobs)
    values = [0] * len(jobs)

    def visit(a):
        if a == len(starts):
            return 1
        kind, i = starts[a]
        j = jobs[i]
        u, v = (j.assigned, j.published) if not kind else (j.pickup, j.returned)
        cases = 0
        for w in range(d):
            if release[w] > u or ends[w] >= u:
                continue
            old = ends[w], last[w]
            ends[w] = v
            last[w] = (kind, i)
            if kind == 0:
                owners[i] = w
            count = visit(a + 1)
            cases += count
            ends[w], last[w] = old
            if kind == 2 and count:
                values[i] |= p.SAME if w == owners[i] else p.DIFFERENT
                if last[w] == (0, i):
                    values[i] |= p.IDLE
        return cases

    return key, visit, values


def main():
    """Repeated worker labels can stand for the same order and release set."""
    cache = {}
    total = Counter()
    for n, d in product(range(1, 4), repeat=2):
        for win in sorted({1, 2, 4 * d}):
            for jobs in schedules(n, d, win):
                total["inputs"] += 1
                for all_first in (False, True):
                    key, visit, values = brute(jobs, d, all_first)
                    if key not in cache:
                        count = visit(0)
                        assert count > 0
                        cache[key] = values
                        total["unique"] += 1
                        total["assignments"] += count
                    f = p.Flow(jobs, d, all_first)
                    actual = [f.relation(i) for i in range(n)]
                    assert cache[key] == actual
                    total["pairs"] += n
                    for i, v in enumerate(actual):
                        total["forced"] += not (v & p.SAME)
                        total["optional"] += (v & 3) == 3
                        total["through_job_only"] += bool(v & p.SAME) and not bool(v & p.IDLE)
                        total["compulsory"] += not (v & p.DIFFERENT)
    assert total["inputs"] == 20001
    assert total["forced"] + total["optional"] + total["compulsory"] == total["pairs"]
    print("checked", *total.items())


if __name__ == "__main__":
    assert __debug__
    main()
