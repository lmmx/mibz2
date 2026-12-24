#!/usr/bin/env python3
"""Finite checks of packed endpoint schedules; no performance measurements.

Run: python3 check.py
Only standard-library Python is required. The scalar oracle uses list edits.
Counts concern packed link words only, not widths, handles, rules or spills.
"""

from collections import Counter
from itertools import permutations
import json
import random


def pack(p, n):
    return p | (n << 16)


def prev(w):
    return w & 65535


def nxt(w):
    return w >> 16


def words(orders):
    out = {}
    for side, order in enumerate(orders):
        out[side, 0] = pack(order[-1] if order else 0, order[0] if order else 0)
        for i, node in enumerate(order):
            out[side, node] = pack(
                order[i - 1] if i else 0, order[i + 1] if i + 1 < len(order) else 0
            )
    return out


class Plan:
    def __init__(self, backing, cache):
        self.backing = backing
        self.values = dict(cache)
        self.reads = set()
        self.edits = {}

    def get(self, side, node):
        key = side, node
        if key not in self.values:
            self.values[key] = self.backing[key]
            self.reads.add(key)
        return self.values[key]

    def put(self, side, node, p=None, n=None):
        e = self.edits.setdefault((side, node), [None, None])
        for slot, value in enumerate((p, n)):
            if value is not None:
                assert e[slot] is None or e[slot] == value
                e[slot] = value

    def finish(self):
        result = {}
        for (side, node), (p, n) in self.edits.items():
            if p is None or n is None:
                old = self.get(side, node)
                if p is None:
                    p = prev(old)
                if n is None:
                    n = nxt(old)
            result[side, node] = pack(p, n)
        return result


def strict(plan, side, winner, loser):
    q = prev(plan.get(side, loser))
    if q == winner:
        return
    s = nxt(plan.get(side, winner))
    plan.put(side, q, n=0)
    plan.put(side, 0, p=q)
    plan.put(side, loser, p=winner, n=s)
    plan.put(side, winner, n=loser)
    plan.put(side, s, p=loser)


def pop(plan, side, node):
    p = prev(plan.get(side, node))
    plan.put(side, p, n=0)
    plan.put(side, 0, p=p)


def step_plan(backing, cache, x, y, kind):
    plan = Plan(backing, cache)
    if kind == "A":
        strict(plan, 1, x, y)
    elif kind == "B":
        strict(plan, 0, y, x)
    elif kind == "C":
        assert x == y
        pop(plan, 0, x)
        pop(plan, 1, x)
    else:
        assert kind == "T" and x != y
        yw = plan.get(0, y)
        u, v = prev(yw), nxt(yw)
        if v == x:
            plan.put(0, u, n=x)
            plan.put(0, x, p=u, n=0)
        else:
            p = prev(plan.get(0, x))
            plan.put(0, p, n=0)
            plan.put(0, 0, p=p)
            plan.put(0, x, p=u, n=v)
            plan.put(0, u, n=x)
            plan.put(0, v, p=x)
        pop(plan, 1, y)
    return plan, plan.finish()


def oracle(orders, kind):
    top, bot = map(list, orders)
    x, y = top[-1], bot[-1]
    if kind == "A":
        bot.pop()
        bot.insert(bot.index(x) + 1, y)
    elif kind == "B":
        top.pop()
        top.insert(top.index(y) + 1, x)
    elif kind == "T":
        top.pop()
        top[top.index(y)] = x
        bot.pop()
    else:
        assert x == y
        top.pop()
        bot.pop()
    return top, bot


def expected_writes(orders, kind):
    top, bot = orders
    x, y = top[-1], bot[-1]
    if kind in ("A", "B"):
        active, winner = (bot, x) if kind == "A" else (top, y)
        d = len(active) - active.index(winner) - 2
        return 0 if d == 0 else 4 if d == 1 else 5
    if kind == "C":
        return 2 if len(top) == 1 else 4
    pos = top.index(y)
    if pos == len(top) - 2:
        return 4
    return 7 - (pos == 0) - (pos == len(top) - 3)


def verify_step(orders, kind):
    before = words(orders)
    cache = {(s, 0): before[s, 0] for s in (0, 1)}
    x, y = orders[0][-1], orders[1][-1]
    plan, writes = step_plan(before, cache, x, y, kind)
    after = words(oracle(orders, kind))
    actual = dict(before)
    actual.update(writes)
    assert all(actual[key] == val for key, val in after.items())
    changed = {key for key, val in after.items() if before[key] != val}
    assert set(writes) == changed
    assert len(writes) == expected_writes(orders, kind)
    return len(plan.reads), len(writes)


def verify_phase(orders, k):
    before = words(orders)
    winner = orders[0][-1]
    bottom = list(orders[1])
    losers = list(reversed(bottom[-k:]))
    assert winner not in losers
    plan = Plan(before, {(s, 0): before[s, 0] for s in (0, 1)})
    first, last = losers[-1], losers[0]
    for node in losers:
        plan.get(1, node)
    p = prev(plan.get(1, first))
    if p != winner:
        s = nxt(plan.get(1, winner))
        plan.put(1, p, n=0)
        plan.put(1, 0, p=p)
        plan.put(1, first, p=winner)
        plan.put(1, last, n=s)
        plan.put(1, winner, n=first)
        plan.put(1, s, p=last)
        count = 6 - (k == 1) - (p == s)
    else:
        count = 0
    writes = plan.finish()
    current = tuple(map(list, orders))
    for node in losers:
        assert current[1][-1] == node
        current = oracle(current, "A")
    after = words(current)
    actual = dict(before)
    actual.update(writes)
    assert all(actual[key] == val for key, val in after.items())
    changed = {key for key, val in after.items() if before[key] != val}
    assert set(writes) == changed
    assert len(writes) == count
    return count


def window_keyset(values, backing):
    """Fill the six-slot sentinel/tail/predecessor window, deduplicating aliases."""
    keep = set()
    extra = set()
    for side in (0, 1):
        keep.add((side, 0))
        tail = prev(values[side, 0])
        if not tail:
            continue
        for node in (tail,):
            key = side, node
            if key not in values:
                values[key] = backing[key]
                extra.add(key)
            keep.add(key)
        p = prev(values[side, tail])
        if p:
            key = side, p
            if key not in values:
                values[key] = backing[key]
                extra.add(key)
            keep.add(key)
    return keep, extra


def check_window(rng, trials=1000):
    totals = Counter()
    peaks = {}
    for _ in range(trials):
        n = rng.randrange(2, 19)
        top = list(range(1, n + 1))
        bottom = rng.sample(top, n)
        orders = top, bottom
        widths = {i: rng.randrange(1, 33) for i in top}
        backing = words(orders)
        values = {(s, 0): backing[s, 0] for s in (0, 1)}
        keep, _ = window_keyset(values, backing)
        cache = {key: values[key] for key in keep}
        dirty = set()
        while orders[0]:
            x, y = orders[0][-1], orders[1][-1]
            a, b = widths[x], widths[y]
            kind = "C" if x == y else "A" if a > b else "B" if a < b else "T"
            plan, writes = step_plan(backing, cache, x, y, kind)
            orders = oracle(orders, kind)
            if kind == "A":
                widths[x] -= b
            elif kind == "B":
                widths[y] -= a
            values = plan.values
            values.update(writes)
            dirty.update(writes)
            after = words(orders)
            assert all(values.get(key, backing[key]) == val for key, val in after.items())
            keep, refill = window_keyset(values, backing)
            evicted = {key for key in dirty if key not in keep and key in after}
            for key in evicted:
                backing[key] = values[key]
            reads = len(plan.reads | refill)
            stores = len(evicted)
            maxima = peaks.setdefault(kind, [0, 0])
            maxima[0] = max(maxima[0], reads)
            maxima[1] = max(maxima[1], stores)
            assert reads <= {"A": 3, "B": 3, "T": 5, "C": 2}[kind]
            assert stores <= {"A": 3, "B": 3, "T": 3, "C": 0}[kind]
            totals[kind] += 1
            cache = {key: values[key] for key in keep}
            dirty &= keep
            assert all(cache.get(key, backing[key]) == val for key, val in after.items())
        for key in dirty:
            backing[key] = cache[key]
        assert backing[0, 0] == backing[1, 0] == 0
    return dict(totals), peaks


def main():
    classes = Counter()
    phases = Counter()
    read_write = Counter()
    for n in range(1, 9):
        top = list(range(1, n + 1))
        for bottom in permutations(top):
            orders = top, list(bottom)
            x, y = top[-1], bottom[-1]
            kinds = ("C",) if x == y else ("A", "B", "T")
            for kind in kinds:
                r, w = verify_step(orders, kind)
                classes[kind] += 1
                read_write[kind, r, w] += 1
            for k in range(1, len(bottom) - bottom.index(x)):
                phases[verify_phase(orders, k)] += 1
    window, peaks = check_window(random.Random(20261210))
    print(
        json.dumps(
            {
                "step_cases": sum(classes.values()),
                "step_classes": dict(classes),
                "phase_cases": sum(phases.values()),
                "phase_write_histogram": dict(sorted(phases.items())),
                "window_traces": 1000,
                "window_steps": sum(window.values()),
                "window_step_classes": window,
                "window_max_link_reads_and_writebacks": peaks,
                "all_checks_passed": True,
            },
            indent=2,
            sort_keys=True,
        )
    )


if __name__ == "__main__":
    main()
