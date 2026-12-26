#!/usr/bin/env python3
"""Small integer examples, a split and deliberate corruption of certificates."""

from copy import deepcopy
from itertools import product

from certificate import Row, SCALE, check, score, upper


def rejected(rows, proof):
    """A malformed proof or an invalid optimum must not be silently accepted."""
    try:
        check(rows, proof)
    except (AssertionError, KeyError, TypeError, ValueError):
        return
    raise AssertionError(proof)


def main():
    """Two conflicting preferred colors, a non-binding third job, and signed prices."""
    rows = [Row(0, 3, 0, 15, 3, 0), Row(1, 4, 0, 10, 3, 1), Row(5, 8, 1, 9, 2, 1)]
    workers = [0, 1, 1]
    base = dict(workers=workers, groups=[[3, dict(prices=[[1, 0, 10 * SCALE]])]])
    assert check(rows, base)[0] == 24
    assert score(rows, [1, 0, 1]) == 19
    assert upper(rows, [3, 3, 2], [[1, 0, 10 * SCALE - 1]]) == 24
    assert upper(rows, [3, 3, 2], [[1, 0, 9 * SCALE]]) == 25
    proof = dict(choose=[0, 0], yes=base["groups"][0][1], no=dict(prices=[]))
    node = dict(workers=workers, groups=[[3, proof]])
    assert check(rows, node)[0] == 24
    n = 0
    for w in product(range(2), repeat=3):
        if list(w) != workers:
            rejected(rows, {**base, "workers": list(w)})
            n += 1
    for prices in (
        [],
        [[1, 0, 9 * SCALE]],
        [[0, 0, 10 * SCALE]],
        [[1, 1, 10 * SCALE]],
        [[1, 0, 10 * SCALE]] * 2,
        [[1, 0, -1]],
        [[1, 0, 0]],
        [[1, 0, 1.0]],
        [[-1, 0, 5]],
        [[3, 0, 5]],
        [[1, -1, 1]],
        [[1, 10, 1]],
    ):
        rejected(rows, dict(workers=workers, groups=[[3, dict(prices=prices)]]))
        n += 1
    for field in ("choose", "yes", "no"):
        obj = deepcopy(node)
        del obj["groups"][0][1][field]
        rejected(rows, obj)
        n += 1
    for b in ([0, 2], [2, 1], [2, 0], [3, 0], [-1, 0]):
        rejected(rows, dict(workers=workers, groups=[[3, {**proof, "choose": b}]]))
        n += 1
    for record in (
        dict(workers=workers, groups=[]),
        dict(workers=workers[:-1], groups=base["groups"]),
        dict(workers=workers, groups=[[2, base["groups"][0][1]]]),
        dict(workers=workers, groups=[[0, proof]]),
    ):
        rejected(rows, record)
        n += 1
    # A signed residual still gives an exact bound.
    single = [Row(0, 1, 0, 5, 1, 0)]
    assert upper(single, [1], [[0, 0, 7 * SCALE]]) == 5
    print(
        "valid unsplit and split optimum",
        24,
        "rejections",
        n,
        "signed and integer rounding checked",
    )


if __name__ == "__main__":
    assert __debug__
    main()
