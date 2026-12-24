#!/usr/bin/env python3
"""Check the raw-run lower bound for placing a single known long Phi phrase.

Run python3 phi_lower_check.py with assertions enabled. The program constructs
each BWT from an Euler tour and independently recovers SA and Psi by stable
sorting. Its recovered text is for verification, not a proposed decoding cost.
"""

from itertools import groupby


def euler(edges, start, vertices):
    """In the prepending graph edge e goes from e % vertices to e // 5."""
    outgoing = [[] for _ in range(vertices)]
    for edge in edges:
        outgoing[edge % vertices].append(edge)
    stack = [(start, None)]
    tour = []
    while stack:
        vertex = stack[-1][0]
        if outgoing[vertex]:
            edge = outgoing[vertex].pop()
            stack.append((edge // 5, edge))
        else:
            _, edge = stack.pop()
            if edge is not None:
                tour.append(edge)
    return tour[::-1]


def rotate_after(tour, edge):
    cut = tour.index(edge) + 1
    return tour[cut:] + tour[:cut]


def tours(k):
    m = 5**k
    n0 = 5 * m
    A, B = n0 - 5, n0 - 4
    vertices = euler(range(m), 0, m // 5)
    h = [5 * vertices[(i + 1) % m] + v % 5 for i, v in enumerate(vertices)]
    slot = next(e % 5 for e in h if e // 5 == m - 1)
    assert slot != 4

    def relabel(e):
        out = 0
        for i in range(k + 1):
            digit = e // (5**i) % 5
            out += (slot if digit == 0 else 0 if digit == slot else digit) * 5**i
        return out

    h = rotate_after(list(map(relabel, h)), A)
    residual = euler(sorted(set(range(n0)) - set(h)), m - 1, m)
    v = B % m
    u = residual[residual.index(B) - 1]
    if u % 5 == 0:
        # Cycle the successors at three incoming edges in cyclic order.
        more = [e for e in residual if e // 5 == v and e != u][:2]
        i, j, z = sorted(residual.index(e) + 1 for e in [u] + more)
        residual = residual[:i] + residual[j:z] + residual[i:j] + residual[z:]
    residual = rotate_after(residual, B)
    u = residual[-2]
    assert h[-1] == A and residual[-1] == B and u // 5 == v and u % 5 != 0
    assert len(h) == m and len(residual) == 4 * m
    return h, residual


def verify(column, k, T, u):
    n0 = len(column)
    A, B = n0 - 5, n0 - 4
    M = 5 * T
    N = n0 + M
    y = B + M
    L = column[:A] + [5] * M + column[A:]
    runs = [(c, sum(1 for _ in g)) for c, g in groupby(L)]
    heads = {0} | {i for i in range(1, N) if L[i] != L[i - 1]}
    assert len(heads) == len(runs)
    psi = sorted(range(N), key=L.__getitem__)
    sa = [-1] * N
    text = bytearray()
    row = u
    for pos in range(N):
        assert sa[row] == -1
        sa[row] = pos
        row = psi[row]
        text.append(L[row])
    assert row == u
    order = sorted(heads, key=sa.__getitem__)
    assert order[0] == u
    lengths = {r: (sa[s] - sa[r]) % N for r, s in zip(order, order[1:] + order[:1])}
    assert {r for r, size in lengths.items() if size >= T + 1} == set(range(y, y + 4))
    assert lengths[y] == T + 1
    assert sa[y] == N - T - 1
    assert sa[y - 1] + T + 1 < sa[y]
    assert text[sa[y - 1] : sa[y - 1] + T + 1] == text[sa[y] :]
    a, b = y - 1, y
    for i in range(T + k + 1):
        assert (L[psi[a]] == L[psi[b]]) == (i < T + k)
        if 1 <= i <= T:
            assert b == y - 5 * i and b not in heads
        elif i == T + 1:
            assert b == u and b in heads
        a, b = psi[a], psi[b]
    return runs, sa[y] - sa[y - 1]


def verify_length(column, k):
    """Fix both SA samples and vary the phrase length with a two-lane lift.

    Use T = 6m for this arm. Split the last occurrence of each of two
    letters into private ordered subletters. Only the second split reverses
    the lane order. The new primary and query are 2A* and 2A* + 1.
    """
    m = 5**k
    T = 6 * m
    padded = column[:-5] + [5] * (5 * T) + column[-5:]
    n = len(padded)
    A_star, B_star = n - 5, n - 4
    doubled = []
    for i, v in enumerate(padded):
        if i == A_star:
            doubled.extend((3 * v + 1, 3 * v + 2))
        elif i == B_star:
            doubled.extend((3 * v + 2, 3 * v + 1))
        else:
            doubled.extend((3 * v, 3 * v))
    assert len(set(doubled)) == 10
    runs = [(c, sum(1 for _ in g)) for c, g in groupby(doubled)]
    heads = {0} | {i for i in range(1, 2 * n) if doubled[i] != doubled[i - 1]}
    psi = sorted(range(2 * n), key=doubled.__getitem__)
    sa = [-1] * (2 * n)
    primary = 2 * A_star
    row = primary
    for pos in range(2 * n):
        assert sa[row] == -1
        sa[row] = pos
        row = psi[row]
    assert row == primary and sa[primary + 1] == n and primary + 1 in heads
    D = sa[2 * B_star] - n
    assert m + T <= D < n
    a, b = primary, primary + 1
    for j in range(D):
        a, b = psi[a], psi[b]
        assert (b in heads) == (j == D - 1)
        assert (doubled[a] != doubled[b]) == (j == D - 1)
    assert b == 2 * B_star
    return runs, D


def trial(k):
    m = 5**k
    n0 = 5 * m
    T = 13 * m
    B = n0 - 4
    h, residual = tours(k)
    u = residual[-2]
    tour = h + residual
    assert sorted(tour) == list(range(n0))
    column = [0] * n0
    for edge, successor in zip(tour, tour[1:] + tour[:1]):
        assert edge // 5 == successor % m
        column[edge] = successor // m
    base, distance = verify(column, k, T, u)
    assert distance == m + T
    lifted, length = verify_length(column, k)
    assert length == 7 * m
    index = {edge: i for i, edge in enumerate(residual)}
    used = set()
    lifted_used = set()
    count = 0
    for a in h:
        if a % 5 not in (1, 2, 3) or a // 5 in (m - 1, B % m):
            continue
        start = a - a % 5
        b, c = sorted({start + 1, start + 2, start + 3} - {a}, key=index.__getitem__)
        alt = column.copy()
        alt[a], alt[b], alt[c] = column[b], column[c], column[a]
        changed, d = verify(alt, k, T, u)
        assert d > distance
        assert [z[1] for z in base] == [z[1] for z in changed]
        support = {i for i, z in enumerate(base) if z != changed[i]}
        assert len(support) == 3 and not support & used
        used.update(support)
        new_lift, new_length = verify_length(alt, k)
        assert new_length > length
        assert [z[1] for z in lifted] == [z[1] for z in new_lift]
        diff = {i for i, z in enumerate(lifted) if z != new_lift[i]}
        assert len(diff) == 3 and not diff & lifted_used
        lifted_used.update(diff)
        count += 1
    assert count >= 3 * m // 5 - 2
    print(
        f"k={k} N={n0 + 5 * T} r={len(base)} primary={u} y={B + 5 * T} "
        f"length={T + 1} long_heads=4 disjoint_triples={count}"
    )
    print(
        f"lifted k={k} N={70 * m} r={len(lifted)} primary={70 * m - 10} "
        f"y={70 * m - 9} length={length} jump={70 * m - 8} disjoint_triples={count}"
    )


if __name__ == "__main__":
    for order in (1, 2, 3):
        trial(order)
