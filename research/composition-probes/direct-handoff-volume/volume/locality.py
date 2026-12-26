#!/usr/bin/env python3
"""Offline fixed-order finisher assignment. The decoder never consumes an assignment."""

from bisect import bisect_left
from collections import Counter
from dataclasses import replace
from pathlib import Path
import sys

import gates as g
from gates import check
from plan import apply_composition_overlap


def availability(jobs, d, mass):
    """Freeze all plan intervals and the first known appearance of each worker."""
    first = [4 * len(jobs)] * d
    plans = [[] for _ in range(d)]
    writes = [[] for _ in range(d)]
    for j in jobs:
        p, w = j.planner, j.finisher
        first[p] = min(first[p], j.assigned)
        first[w] = min(first[w], j.pickup)
        plans[p].append((j.assigned, j.published))
        writes[w].append((j.pickup, j.returned))

    def clash(calendar, lo, hi):
        k = bisect_left(calendar, (hi,))
        return k > 0 and calendar[k - 1][1] > lo

    c = Counter()
    lists = []
    alone = set()
    for i, j in enumerate(jobs):
        a, b, p = j.pickup, j.returned, j.planner
        allow = tuple(w for w, cal in enumerate(plans) if first[w] <= a and not clash(cal, a, b))
        assert j.finisher in allow
        lists.append(allow)
        if p == j.finisher:
            c["local"] += mass[i]
            alone.add(i)
            continue
        c["remote"] += mass[i]
        c["jobs"] += 1
        if clash(plans[p], a, a + 1):
            c["planning"] += mass[i]
        elif clash(writes[p], a, a + 1):
            c["writing"] += mass[i]
        else:
            c["open"] += mass[i]
        if p not in allow:
            c["plan_clash"] += mass[i]
        elif clash(writes[p], a, b):
            c["other_write"] += mass[i]
        else:
            c["free"] += mass[i]
            alone.add(i)
    assert sum(c[k] for k in ("planning", "writing", "open")) == c["remote"]
    assert sum(c[k] for k in ("plan_clash", "other_write", "free")) == c["remote"]
    assert c["open"] >= c["free"] and c["local"] + c["remote"] == sum(mass)
    return lists, alone, c


def individual(jobs, mass, d, usable):
    """Solve the independent local-only relaxation by weighted interval scheduling."""
    n = len(jobs)
    starts = [j.pickup for j in jobs]
    assert all(x < y for x, y in zip(starts, starts[1:]))
    # Slot h of each table is the best local value among indices h..n.
    dp = [[0] * (n + 1) for _ in range(d)]
    jump = [bisect_left(starts, j.returned) for j in jobs]
    for i in reversed(range(n)):
        for v in dp:
            v[i] = v[i + 1]
        if i in usable:
            v = dp[jobs[i].planner]
            v[i] = max(v[i], mass[i] + v[jump[i]])
    chosen = set()
    for w, v in enumerate(dp):
        i = 0
        while i < n:
            if v[i] > v[i + 1]:
                assert jobs[i].planner == w and i in usable
                chosen.add(i)
                i = jump[i]
            else:
                i += 1
    best = sum(x[0] for x in dp)
    assert sum(mass[i] for i in chosen) == best
    return best, chosen, dp, jump


def parts(jobs):
    """A gap between finish intervals disconnects choices across it."""
    begin = end = 0
    for i, j in enumerate(jobs):
        if i and j.pickup > end:
            yield begin, i
            begin = i
        end = max(end, j.returned)
    yield begin, len(jobs)


def value(jobs, mass, assignment):
    """Total logical payload originally planned by the chosen finish worker."""
    return sum(x for j, x, w in zip(jobs, mass, assignment, strict=True) if j.planner == w)


def solve(jobs, mass, d, lists, alone):
    """Exact sweep. Merge equal occupied-worker states, prune by the local-only upper bound."""
    n = len(jobs)
    lo, keep, _, _ = individual(jobs, mass, d, alone)
    assignment = bytearray(j.planner if i in keep else j.finisher for i, j in enumerate(jobs))
    assert value(jobs, mass, assignment) == lo
    allowed = {i for i, j in enumerate(jobs) if j.planner in lists[i]}
    hi, _, dp, jump = individual(jobs, mass, d, allowed)
    assert lo <= hi
    stats = Counter(lower=lo, upper=hi)
    for a, b in parts(jobs):
        stats["groups"] += 1
        ceiling = sum(v[a] - v[b] for v in dp)
        floor = value(jobs[a:b], mass[a:b], assignment[a:b])
        assert floor <= ceiling
        if floor == ceiling:
            continue
        stats["search"] += 1
        suffix = sum(v[b] for v in dp)
        states = {(0,) * d: (0, b"")}
        for i in range(a, b):
            if not states:
                break
            future = i + 1
            bound = sum(v[future] for v in dp) - suffix
            level = {}
            for state, (gain, path) in states.items():
                # Each nonzero slot is the next eligible finish index for that worker.
                for w in lists[i]:
                    if state[w]:
                        continue
                    newgain = gain + (mass[i] if w == jobs[i].planner else 0)
                    if newgain + bound <= floor:
                        continue
                    free = tuple(z if z > future else 0 for z in state)
                    if jump[i] > future:
                        free = free[:w] + (jump[i],) + free[w + 1 :]
                    if free in level and level[free][0] >= newgain:
                        continue
                    penalty = sum(dp[k][future] - dp[k][z] for k, z in enumerate(free) if z)
                    if newgain + bound - penalty <= floor:
                        continue
                    level[free] = (newgain, path + bytes([w]))
            states = level
            stats["peak"] = max(stats["peak"], len(states))
            stats["states"] += len(states)
        if states:
            assert list(states) == [(0,) * d]
            ((score, path),) = states.values()
            assert floor < score <= ceiling and len(path) == b - a
            assignment[a:b] = path
    assert len(assignment) == n
    stats["best"] = value(jobs, mass, assignment)
    assert lo <= stats["best"] <= hi
    return stats, assignment


def verify(jobs, mass, d, assignment, window):
    """Replay the complete witness and compare all assignments and job ownership at both ends."""
    first = [4 * len(jobs)] * d
    for j in jobs:
        first[j.planner] = min(first[j.planner], j.assigned)
        first[j.finisher] = min(first[j.finisher], j.pickup)
    trial = [replace(j, finisher=w) for j, w in zip(jobs, assignment, strict=True)]
    for (k, i, w), (l, h, x) in zip(g.ordered(jobs), g.ordered(trial), strict=True):
        assert (k, i) == (l, h)
        if k < 2:
            assert w == x
        else:
            assert x == assignment[i] and first[x] <= jobs[i].pickup
    original = g.walk(jobs, d, window, mass)
    updated = g.walk(trial, d, window, mass)
    assert (original[0], original[2:]) == (updated[0], updated[2:])
    return trial


def optimize(jobs, d, mass, window):
    """Return absolute stock and a legal witness with maximum retained payload."""
    lists, alone, t = availability(jobs, d, mass)
    stats, choices = solve(jobs, mass, d, lists, alone)
    trial = verify(jobs, mass, d, choices, window)
    t.update(stats)
    assert t["local"] <= t["lower"] <= t["local"] + t["free"]
    assert t["best"] == sum(v for v, j in zip(mass, trial, strict=True) if j.planner == j.finisher)
    assert t["remote"] - (t["best"] - t["local"]) >= t["plan_clash"]
    t["changes"] = sum(a.finisher != b.finisher for a, b in zip(jobs, trial, strict=True))
    t["gain"] = t["best"] - t["local"]
    return t, trial


CLASH = "local remote jobs planning writing open plan_clash other_write free".split()
OPT = "local lower best upper gain changes groups search peak states".split()


def report(root):
    """Use a byte denominator with the original per-transfer sensitivity."""
    receipt = set((Path(__file__).parent / "replay.txt").read_text().splitlines())
    print("stock layout arm input request", *CLASH)
    print("opt layout arm input request", *OPT)
    print("price layout arm input request exposure gross debit net adjusted break_even_exposure")
    counts = Counter()
    size = 0

    def mark(tag, ok):
        counts[tag, "met" if ok else "miss"] += 1
        if not ok:
            print("miss", label, tag)

    differ = 0
    for label, d, rows, jobs in g.cases(root):
        size += len(jobs)
        t, trial = optimize(jobs, d, list(map(check.payload, rows)), 4 * d)
        layout, arm, name, req = label.split()
        width = int(req)
        # Re-run the original vector, capacity and free-stack checks with the witness.
        lines = g.r.trace_path(root, layout, arm, name, width).read_text().splitlines()
        for j in trial:
            for seq in (j.pickup, j.returned):
                u = lines[seq + 1].split()
                u[1] = str(j.finisher)
                lines[seq + 1] = " ".join(u)
        assert g.r.verify(rows, width, lines) == trial
        assert any(
            s.startswith(f"exchange {label} {t['jobs']} ") and int(s.split()[8]) == t["remote"]
            for s in receipt
        )
        print("stock", label, *(t[k] for k in CLASH))
        print("opt", label, *(t[k] for k in OPT))
        if d == 1:
            assert t["gain"] == t["remote"] == 0
        if name != "wikidata-x4" or d == 1:
            continue
        v = t["gain"]
        if width == 10:
            mark("plan_clash", 2 * t["plan_clash"] > t["remote"])
            mark("any_clash", 5 * t["free"] < t["remote"])
            mark("positive", v > 0)
            mark("below_debit", v < 21080000)
            differ += t["best"] < t["upper"]
        mark("fraction", 100 * v < 15 * t["remote"])
        for rate in (1, 0.25, 0):
            gross = rate * v / 34000000
            net = gross - 0.620
            wall, _ = apply_composition_overlap(125.7675, 125.7675 - net)
            print(
                "price",
                label,
                rate,
                f"{gross:.8f}",
                0.620,
                f"{net:.8f}",
                f"{125.7675 - wall:.8f}",
                f"{21080000 / v:.5f}" if v else "-",
            )
            if rate == 0.25:
                mark("loss", net < 0)
    assert size == 52704
    print("differ", differ, "of 4", differ >= 1)
    for (k, result), v in sorted(counts.items()):
        print("condition", k, result, v)


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]))
