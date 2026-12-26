#!/usr/bin/env python3
"""Check each blocked-interval calculation against every small schedule and planted gates."""

from collections import Counter
from itertools import product

from gates import Task, walk


def schedules(n, d, window):
    """Enumerate all mutex orders, quotienting workers by first appearance."""
    tasks = [[-1] * 6 for _ in range(n)]
    step = [0] * n
    workers = [None] * d

    def visit(e, seen):
        if e == 4 * n:
            yield [Task(*t) for t in tasks]
            return
        # Stage 0 unassigned, 1 planning, 2 waiting, 3 writing, 4 returned.
        p = next((i for i, k in enumerate(step) if k < 3), n)
        a = next((i for i, k in enumerate(step) if k == 0), n)
        for w in range(min(seen + 1, d)):
            old = workers[w]
            if old is not None:
                i = old
                workers[w] = None
                assert step[i] in (1, 3)
                tasks[i][2 if step[i] == 1 else 5] = e
            else:
                if p < n and step[p] == 2:
                    i = p
                    tasks[i][3:5] = [e, w]
                elif a < n and a - p < window:
                    i = a
                    tasks[i][0:2] = [e, w]
                else:
                    continue
                workers[w] = i
            step[i] += 1
            yield from visit(e + 1, max(w + 1, seen))
            step[i] -= 1
            workers[w] = old

    yield from visit(0, 0)


def exhaustive():
    """Test each endpoint including one-state intervals and never-assigned workers."""
    counts = Counter()
    for n, d in product(range(1, 4), repeat=2):
        for window in sorted({1, 2, 4 * d}):
            for jobs in schedules(n, d, window):
                mass = [1 << i for i in range(n)]
                states, blocks, _, _ = walk(jobs, d, window, mass)
                counts["traces"] += 1
                counts["states"] += sum(states.values())
                for key in ("early", "late"):
                    counts[key] += states[key]
                for i, (tag, start, end, free, seen, p, b) in blocks.items():
                    # Check the maxima using intervals, without the incremental counters.
                    active = set()
                    started = set()
                    pending = set()
                    for k, j in enumerate(jobs):
                        if j.assigned < end:
                            started.add(j.planner)
                            if j.published >= end:
                                active.add(j.planner)
                            elif j.pickup >= end:
                                pending.add(k)
                        if j.pickup < end:
                            started.add(j.finisher)
                            if j.returned >= end:
                                active.add(j.finisher)
                    assert d - len(active) == free and len(started - active) == seen
                    assert len(pending) == p and sum(mass[k] for k in pending) == b
                    counts["unseen"] += free > seen
                    counts["single"] += end - start == 1
    assert len(counts) == 6 and min(counts.values()) > 0
    print("small", *counts.items())


def plant(d):
    """Only plan zero stays in flight when the other D−1 workers hit 4D."""
    window = 4 * d
    n = window + 1
    jobs = [Task(0, 0, 2 * window - 1, 2 * window, 0, 2 * window + 1)]
    for i in range(1, window):
        jobs.append(
            Task(
                2 * i - 1,
                (i - 1) % (d - 1) + 1,
                2 * i,
                2 * window + 2 * i,
                0,
                2 * window + 2 * i + 1,
            )
        )
    jobs.append(Task(4 * window, 0, 4 * window + 1, 4 * window + 2, 1, 4 * window + 3))
    _, blocks, _, peak = walk(jobs, d, window, [3] * n)
    assert peak == window
    assert blocks == {
        0: ("early", 2 * window - 3, 2 * window - 1, d - 1, d - 1, window - 1, 3 * (window - 1)),
        window: ("late", 4 * window, 4 * window + 1, d - 1, d - 1, 0, 0),
    }
    print("planted", d, *blocks.items())


if __name__ == "__main__":
    assert __debug__
    exhaustive()
    for d in (2, 8, 10):
        plant(d)
