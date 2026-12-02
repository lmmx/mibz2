"""Deterministic exhaustive falsifier and certificate checker; no timing claims."""

import itertools
import json
import random
from dataclasses import replace
from functools import lru_cache
from pathlib import Path

from oracle import certify, dispatch, literal, validate


def enumerate_cost(p, shortcuts, start, horizon):
    # Independent top-down path enumeration, following original rows directly.
    # Memoisation merges identical (row, remaining) subproblems, not choices.
    @lru_cache(None)
    def visit(row, remaining):
        if remaining == 0:
            return 0
        result = 1 + visit(p[row], remaining - 1)
        for shortcut in shortcuts:
            if shortcut.row != row:
                continue
            if len(shortcut.word) >= remaining:
                result = min(result, 1)
            else:
                result = min(
                    result, 1 + visit(shortcut.destination, remaining - len(shortcut.word))
                )
        return result

    return visit(start, horizon)


def check(p, labels, shortcuts, start, horizon):
    expected = literal(p, labels, start, horizon)
    optimal = dispatch(p, labels, shortcuts, start, horizon)
    greedy = dispatch(p, labels, shortcuts, start, horizon, greedy=True)
    for result in (optimal, greedy):
        assert (result["output"], result["destination"]) == expected
    assert optimal["visits"] == enumerate_cost(p, shortcuts, start, horizon)
    assert optimal["visits"] <= greedy["visits"]
    return greedy["visits"] > optimal["visits"]


def main():
    results = {"exhaustive_cases": 0, "greedy_strict_losses": 0}
    for n in range(1, 5):
        labels = tuple(range(n))
        for p in itertools.permutations(range(n)):
            for lengths in itertools.product([0, *range(2, n + 1)], repeat=n):
                shortcuts = [
                    certify(p, labels, row, length)
                    for row, length in enumerate(lengths)
                    if length
                ]
                for start in range(n):
                    for horizon in range(2 * n + 1):
                        results["greedy_strict_losses"] += check(
                            p, labels, shortcuts, start, horizon
                        )
                        results["exhaustive_cases"] += 1
    rng = random.Random(20261202)
    for _ in range(1000):
        n = rng.randrange(1, 13)
        p = list(range(n))
        rng.shuffle(p)
        labels = tuple(rng.randrange(2) for _ in p)
        shortcuts = [
            certify(p, labels, rng.randrange(n), rng.randrange(2, 2 * n + 3))
            for _ in range(rng.randrange(3 * n + 1))
        ]
        start, horizon = rng.randrange(n), rng.randrange(3 * n + 1)
        check(p, labels, shortcuts, start, horizon)
        # Distinct rescue: full suffix closure admits a greedy exchange proof.
        closed = set(shortcuts)
        for shortcut in shortcuts:
            row = p[shortcut.row]
            for length in range(len(shortcut.word) - 1, 1, -1):
                closed.add(certify(p, labels, row, length))
                row = p[row]
        optimal = dispatch(p, labels, closed, start, horizon)
        greedy = dispatch(p, labels, closed, start, horizon, greedy=True)
        assert optimal["visits"] == greedy["visits"]
        assert (greedy["output"], greedy["destination"]) == literal(
            p, labels, start, horizon
        )
    results["seeded_cases"] = 1000
    results["suffix_closed_cases"] = 1000
    family = []
    for horizon in [4, 8, 16, 32, 64, 128, 256]:
        p = tuple(range(1, horizon)) + (0,)
        labels = tuple(range(horizon))
        shortcuts = [certify(p, labels, 0, 2), certify(p, labels, 1, horizon - 1)]
        optimal = dispatch(p, labels, shortcuts, 0, horizon)
        greedy = dispatch(p, labels, shortcuts, 0, horizon, greedy=True)
        assert optimal["visits"] == 2 and greedy["visits"] == horizon - 1
        family.append([horizon, optimal["visits"], greedy["visits"]])
    results["unbounded_gap_H_optimal_greedy"] = family

    # n=7 cycle, output offsets [0,6); records a=[0,3), b=[2,6), c=[3,6).
    p = tuple(range(1, 7)) + (0,)
    labels = tuple(range(7))
    records = [certify(p, labels, r, d) for r, d in [(0, 3), (2, 4), (3, 3)]]
    savings = {}
    for mask in range(8):
        subset = [r for i, r in enumerate(records) if mask & (1 << i)]
        savings[mask] = 6 - dispatch(p, labels, subset, 0, 6)["visits"]
    # Diminishing returns fails for A={b}, B={b,c}, adding a.
    assert savings[3] - savings[2] < savings[7] - savings[6]
    # Increasing returns fails for A={}, B={b}, adding a.
    assert savings[1] - savings[0] > savings[3] - savings[2]
    results["set_savings_mask_abc"] = savings

    good = certify(p, labels, 0, 3)
    invalid = [
        ((0, 0), (0, 1), []),
        ((), (), []),
        (p, labels[:-1], []),
        (p, labels, [replace(good, row=-1)]),
        (p, labels, [replace(good, destination=6)]),
        (p, labels, [replace(good, word=(2, 1, 0))]),
        (p, labels, [replace(good, word=())]),
    ]
    for args in invalid:
        try:
            validate(*args)
        except ValueError:
            continue
        raise AssertionError("invalid contract accepted")
    for start, horizon in [(-1, 2), (7, 2), (0, -1)]:
        try:
            dispatch(p, labels, [], start, horizon)
        except ValueError:
            continue
        raise AssertionError("invalid query accepted")
    results["invalid_contract_rejections"] = len(invalid) + 3
    rendered = json.dumps(results, indent=2, sort_keys=True) + "\n"
    destination = Path(__file__).with_name("results.json")
    if destination.exists():
        assert destination.read_text() == rendered, "recorded results differ"
    else:
        destination.write_text(rendered)
    print(rendered, end="")


if __name__ == "__main__":
    main()
