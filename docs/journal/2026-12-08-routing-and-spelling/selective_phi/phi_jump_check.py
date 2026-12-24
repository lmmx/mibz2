#!/usr/bin/env python3
"""Check the next run-top row lower bound with fixed SA samples.

Run python3 phi_jump_check.py with assertions enabled. Each alternative
changes three disjoint singleton record letters before the two-lane lift.
The actual lifted records have width two at each changed location.
"""

from itertools import groupby
from math import gcd


def tour(m, part, last):
    """Euler tour of one of the three consecutive triples of slots."""
    outgoing = [[] for _ in range(m)]
    for e in range(9 * m):
        if e % 9 // 3 == part:
            outgoing[e % m].append(e)
    stack = [(m - 1, None)]
    reverse = []
    while stack:
        vertex = stack[-1][0]
        if outgoing[vertex]:
            e = outgoing[vertex].pop()
            stack.append((e // 9, e))
        else:
            _, e = stack.pop()
            if e is not None:
                reverse.append(e)
    assert len(reverse) == 3 * m
    i = reverse.index(last)
    return (reverse[i:] + reverse[:i])[::-1]


def trial(m):
    assert m > 1 and gcd(9, m) == 1
    n0 = 9 * m
    A, C, B = n0 - 7, n0 - 5, n0 - 3
    cycle = tour(m, 0, A) + tour(m, 1, C) + tour(m, 2, B)
    assert sorted(cycle) == list(range(n0))
    column = [None] * n0
    for e, f in zip(cycle, cycle[1:] + cycle[:1]):
        assert e // 9 == f % m
        column[e] = f // m

    T = 6 * m
    offset = 9 * T
    n = n0 + offset
    y = 2 * (A + offset) + 1

    def verify(raw):
        padded = raw[:-9] + [9] * offset + raw[-9:]
        doubled = []
        for i, v in enumerate(padded):
            if i in (A + offset, C + offset):
                doubled.extend((3 * v + 1, 3 * v + 2))
            elif i == B + offset:
                doubled.extend((3 * v + 2, 3 * v + 1))
            else:
                doubled.extend((3 * v, 3 * v))
        runs = [(v, sum(1 for _ in g)) for v, g in groupby(doubled)]
        assert len(set(doubled)) == 16
        psi = sorted(range(2 * n), key=doubled.__getitem__)
        row = y - 1
        sa = [-1] * (2 * n)
        for j in range(2 * n):
            assert sa[row] == -1
            sa[row] = j
            row = psi[row]
        assert row == y - 1 and sa[y] == n and doubled[y] != doubled[y - 1]
        z = psi[y]
        length = 1
        while z != 0 and doubled[z - 1] == doubled[z]:
            z = psi[z]
            length += 1
        assert T + 1 <= length < n
        return runs, z, length

    runs, end, length = verify(column)
    assert end == 2 * (B + offset) and length == 3 * m + 3 * T
    alt_end = 2 * (C + offset) + 1
    used = set()
    shortest = n
    for j in range(m - 1):
        a, b, c = 9 * j + 1, 9 * j + 4, 9 * j + 7
        alt = column.copy()
        alt[a], alt[b], alt[c] = column[b], column[c], column[a]
        other, z, d = verify(alt)
        assert z == alt_end
        assert [w for _, w in runs] == [w for _, w in other]
        diff = {i for i, rec in enumerate(runs) if rec != other[i]}
        assert len(diff) == 3 and not diff & used
        assert all(runs[i][1] == 2 for i in diff)
        used.update(diff)
        shortest = min(shortest, d)
    print(
        f"m={m} N={2 * n} r={len(runs)} primary={y - 1} y={y} "
        f"jump={end} variant_jump={alt_end} length={length} "
        f"min_variant_length={shortest} disjoint_triples={len(used) // 3}"
    )


if __name__ == "__main__":
    for size in (5, 25, 125):
        trial(size)
