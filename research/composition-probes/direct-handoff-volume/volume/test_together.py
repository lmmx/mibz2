#!/usr/bin/env python3
"""Check the matching model by enumerating labels without contracting any events."""

from collections import Counter
from itertools import product

from test_gates import schedules
from together import Cover, MODES, gates


def enumerate_workers(c):
    """Enumerate ordinary start choices. Measure the two rewards for every legal matching."""
    occupied = set()
    last = list(range(c.d))
    worker = {}
    pred = {}
    words = {}
    release = [4 * len(c.jobs)] * c.d
    events = gates.ordered(c.jobs)
    for e, (_, _, w) in enumerate(events):
        release[w] = min(release[w], e)
    assert release == c.release

    def visit(e, a, b):
        if e == len(events):
            key = tuple(pred.values())
            assert key not in words
            words[key] = (a, b)
            return
        kind, i, _ = events[e]
        if kind % 2:
            w = worker[i, kind - 1]
            occupied.remove(w)
            visit(e + 1, a, b)
            occupied.add(w)
        else:
            for w in range(c.d):
                if w in occupied or release[w] > e:
                    continue
                occupied.add(w)
                worker[i, kind] = w
                old = last[w]
                v = last[w] = c.node[i, kind]
                pred[v] = old
                x = c.mass[i] if kind == 2 and worker[i, 0] == w else 0
                y = x if old == c.node[i, 0] else 0
                visit(e + 1, a + x, b + y)
                last[w] = old
                occupied.remove(w)

    visit(0, 0, 0)
    return words


def trial(jobs, d, win, mass):
    """Compare every possible immediate predecessor matching and component score."""
    c = Cover(jobs, d, mass)
    answers = enumerate_workers(c)
    n = len(answers)
    terms = []
    for mode in MODES:
        fixed, possible, requests = c.rewards(mode)
        terms.append((fixed, c.pieces(requests), possible))
    best = [0, 0]
    names = list(c.variables)

    def match(k, used, choices):
        if k == len(names):
            yield {**c.original, **choices}
            return
        v = names[k]
        for u in c.variables[v]:
            if u not in used:
                choices[v] = u
                yield from match(k + 1, used | {u}, choices)

    for chosen in match(0, set(), {}):
        answer = answers.pop(tuple(chosen.values()))
        for k, (fixed, groups, possible) in enumerate(terms):
            score = fixed
            for group in groups:
                score += group.revenue({v: chosen[v] for v in group.allowed})
            assert score == answer[k] <= possible
            best[k] = max(best[k], score)
    assert not answers
    assert c.replay(c.original, win) == (
        sum(x for x, t in zip(mass, jobs, strict=True) if t.planner == t.finisher),
        sum(x for i, x in enumerate(mass) if c.original[c.node[i, 2]] == c.node[i, 0]),
    )
    return n, best


def main():
    """Check all schedules in the tiny release and capacity grid."""
    t = Counter()
    for n, d in product(range(1, 4), repeat=2):
        for win in sorted({1, 2, 4 * d}):
            for jobs in schedules(n, d, win):
                qty, best = trial(jobs, d, win, [2 + i**2 for i in range(n)])
                t["cases"] += 1
                t["assignments"] += qty
                t["strict"] += best[0] > best[1]
    assert t["cases"] == 20001
    print("checked", *t.items())


if __name__ == "__main__":
    assert __debug__
    main()
