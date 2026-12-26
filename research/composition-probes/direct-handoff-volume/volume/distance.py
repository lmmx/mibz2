#!/usr/bin/env python3
"""Optimistic byte-LRU capacity at the instant a pending job is picked up."""

from collections import Counter, defaultdict
from pathlib import Path
import sys

from paths import Flow, SAME, IDLE, observed, gates


SIZES = (0, 32, 256, 512, 1024, 1 << 27)
PRIMARY = 256
INF = SIZES[-1]
EMPTY = (0, 0, 0)
MODES = ("full", "tape", "output")


def charges(rows):
    """Disjoint destination bytes add. Unrelated scratch can reuse addresses."""
    plan = []
    finish = []
    for x in rows:
        tape = x["tape"]
        links = 4 * x["links"] if tape and x["ranks"] else 0
        assert not links or links == 2 * tape
        plan.append((0, tape + links, tape))
        finish.append((x["len"], tape, tape))
    return plan, finish


def add(u, v):
    """Sum output and charge only the largest simultaneous scratch footprint."""
    return u[0] + v[0], max(u[1], v[1]), max(u[2], v[2])


def push(pool, value):
    """Keep the Pareto frontier under all three monotone extensions."""
    y, b, t = value
    if any(x <= y and u <= b and v <= t for x, u, v in pool):
        return
    pool[:] = [(x, u, v) for x, u, v in pool if x < y or u < b or v < t]
    pool.append(value)


def price(pool):
    """Each ablation gets the best path of its own."""
    if not pool:
        return None
    return (
        min(x + b for x, b, _ in pool),
        min(x + t for x, _, t in pool),
        min(x for x, _, _ in pool),
    )


def cheapest(flow, i, weights):
    """Follow one unit of worker flow on a legal path from publication to pickup."""
    job = flow.jobs[i]
    a, b = job.published, job.pickup
    costs = defaultdict(list)
    costs[a].append(EMPTY)
    peak = 1
    for e in range(a, b):
        row = costs.pop(e, None)
        if row is None:
            continue
        peak = max(peak, len(row))
        if flow.idle[e]:
            for x in row:
                push(costs[e + 1], x)
        if e in flow.start and flow.start[e] < b:
            kind, k, _ = flow.events[e]
            step = weights[kind // 2][k]
            for x in row:
                push(costs[flow.start[e]], add(x, step))
    return price(costs[b]), max(peak, len(costs[b]))


def recorded(flow, i, weights):
    """Count only whole intervening jobs on the same original worker."""
    j = flow.jobs[i]
    if j.planner != j.finisher:
        return None
    total = EMPTY
    for e in range(j.published + 1, j.pickup):
        kind, k, w = flow.events[e]
        if w == j.planner and kind in (0, 2):
            assert flow.start[e] < j.pickup
            total = add(total, weights[kind // 2][k])
    return price([total])


def room(cap, mass, cost):
    """The modeled capacity cannot exceed either available bytes or live volume."""
    return min(mass, max(0, cap - cost))


FIELDS = "local immediate delayed erased observed tape_seen movable switched tape_new via_empty all tape_all".split()


def account(rows, jobs, d):
    """Return original and individually possible capacities for every charge model."""
    f = Flow(jobs, d, False)
    table = defaultdict(Counter)
    weights = charges(rows)
    original = observed(jobs)
    peak = 0
    for i, x in enumerate(rows):
        stock = gates.check.payload(x)
        tape = x["tape"]
        direct = original[i]
        flags = f.relation(i)
        obs = recorded(f, i, weights)
        low, n = cheapest(f, i, weights)
        peak = max(peak, n)
        assert (low is not None) == bool(flags & SAME)
        if low is None:
            assert obs is None and not direct
            continue
        idle = bool(flags & IDLE)
        assert low[0] >= low[1] >= low[2] >= 0
        assert not idle or low == EMPTY
        if obs is not None:
            assert all(y <= z for y, z in zip(low, obs, strict=True))
            assert not direct or obs == EMPTY
        for k, name in enumerate(MODES):
            for kib in SIZES:
                cap = kib << 10
                c = table[name, kib]
                m = room(cap, stock, low[k])
                t = room(cap, tape, low[k])
                assert 0 <= t <= m
                c["all"] += m
                c["tape_all"] += t
                if obs is None:
                    c["movable"] += stock
                    c["switched"] += m
                    c["tape_new"] += t
                    if idle:
                        c["via_empty"] += m
                else:
                    a = room(cap, stock, obs[k])
                    c["local"] += stock
                    c["observed"] += a
                    c["tape_seen"] += room(cap, tape, obs[k])
                    assert a <= m
                    if direct:
                        c["immediate"] += stock
                    else:
                        c["delayed"] += stock
                        if obs[k] >= cap:
                            c["erased"] += stock
    assert len(table) == len(MODES) * len(SIZES)
    for (name, size), c in table.items():
        assert c["local"] == c["immediate"] + c["delayed"]
        assert 0 <= c["erased"] <= c["delayed"]
        assert c["all"] >= c["observed"] + c["switched"]
        assert c["via_empty"] <= c["switched"] <= c["movable"]
        assert c["tape_all"] >= c["tape_seen"] + c["tape_new"]
        if not size:
            assert not c["all"]
        if size == INF:
            assert c["local"] == c["observed"] and c["movable"] == c["switched"] and not c["erased"]
        if size != INF:
            nxt = table[name, SIZES[SIZES.index(size) + 1]]
            assert all(
                c[k] <= nxt[k]
                for k in ("observed", "all", "switched", "tape_new", "tape_seen", "tape_all")
            )
    return table, peak


def report(root):
    """Compare the order-only eligibility with capacity and with the frozen predictions."""
    prev = (Path(__file__).parent / "paths.txt").read_text().splitlines()
    print("room layout arm file request mode capacity_KiB", *FIELDS)
    print(
        "case layout arm file request movable left via_empty erased delayed links tape output gross_ms peak"
    )
    counts = Counter()
    trials = Counter()
    n = m = peak = 0
    for label, d, rows, jobs in gates.cases(root):
        t, width = account(rows, jobs, d)
        peak = max(peak, width)
        n += 1
        m += len(jobs)
        (before,) = [x for x in prev if x.startswith(f"stock {label} seen ")]
        local, moved, imm = map(int, [before.split()[k] for k in (6, 11, 12)])
        for size in SIZES:
            last = Counter()
            for name in MODES:
                c = t[name, size]
                assert (local, moved, imm) == (c["local"], c["movable"], c["immediate"])
                assert all(
                    last[k] <= c[k]
                    for k in ("all", "observed", "switched", "tape_new", "tape_seen", "tape_all")
                )
                last = c
                if size in (0, INF):
                    continue
                print("room", label, name, size, *(c[k] for k in FIELDS))
        c = t["full", PRIMARY]
        left = c["switched"]
        erased = c["erased"]
        links = t["tape", PRIMARY]["switched"] - left
        tape = t["output", PRIMARY]["switched"] - t["tape", PRIMARY]["switched"]
        print(
            "case",
            label,
            moved,
            left,
            c["via_empty"],
            erased,
            c["delayed"],
            links,
            tape,
            t["output", PRIMARY]["switched"],
            f"{left / 34e6:.8f}",
            width,
        )
        fn, request = label.split()[-2:]

        def track(key, ok):
            trials[key] += 1
            counts[key] += int(ok)
            if not ok:
                print("exception", label, key)

        if fn == "wikidata-x4" and request == "10":
            track("half", 2 * left <= moved)
            track("below", left < 21080000)
            track("erased", 2 * erased > c["delayed"])
            track("links", links >= 1000000)
        if fn == "wikidata-distinct":
            track("third", 3 * left < moved)
    for key, need in zip(
        ("half", "below", "erased", "links", "third"), (4, 3, 3, 2, 4), strict=True
    ):
        assert trials[key] == 4
        print("verdict", key, counts[key], need, "met" if counts[key] >= need else "miss")
    assert n == 52 and m == 52704
    print("verified", n, m, peak)


if __name__ == "__main__":
    assert __debug__
    report(Path(sys.argv[1]))
