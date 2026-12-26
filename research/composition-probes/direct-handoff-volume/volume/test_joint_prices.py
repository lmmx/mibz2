#!/usr/bin/env python3
"""Verify price-generated optima on asymmetric small exact examples."""

from collections import Counter
from copy import deepcopy
import random

from find_joint import Cover, MODES, compute
from test_locality import random_case
from test_together import trial


def rejected(c, mode, record, win):
    """Require full matching and complete bounds for every component."""
    try:
        c.check(mode, record, win)
    except (ValueError, KeyError, AssertionError, TypeError):
        return
    raise AssertionError("corrupted matching or bound was accepted")


def main():
    """Compare every numerical proposal with small exact optima and tampered inputs."""
    r = random.Random(20261226)
    count = Counter()
    for _ in range(175):
        d = r.randrange(2, 5)
        n = r.randrange(3, 7)
        win = r.randrange(1, 5)
        jobs = random_case(r, n, d, win)
        mass = [r.randrange(1, 100) for _ in jobs]
        size, best = trial(jobs, d, win, mass)
        c = Cover(jobs, d, mass)
        count["states"] += size
        for mode, expected in zip(MODES, best, strict=True):
            rec, values = compute(c, mode, win)
            assert values[0] == expected
            count["proofs"] += 1
            if rec:
                bad = deepcopy(rec)
                bad[0][0][0] = -1
                rejected(c, mode, bad, win)
                rejected(c, mode, rec[:-1], win)
                count["invalid"] += 2
            for i, (_, proof) in enumerate(rec):
                if proof:
                    bad = deepcopy(rec)
                    bad[i][1] = None
                    rejected(c, mode, bad, win)
                    count["missing_costs"] += 1
    print("verified", *count.items())


if __name__ == "__main__":
    assert __debug__
    main()
