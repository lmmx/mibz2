"""Exhaustive comparison of moving gap actions with explicit interval lists."""

import itertools
from collections import Counter


def encode(A, B, n):
    """Rebuild the paired gaps directly from two explicit orders."""
    # A and B are in left-to-right order. Positive labels, 0 outside.
    J = [-1] * (n + 1)
    S = [-1] * (n + 1)
    T = [-1] * (n + 1)
    if not A:
        return 0, 0, 0, J, S, T
    x, y = A[-1], B[-1]
    aa = dict(zip([0] + A, A + [0]))
    bb = dict(zip([0] + B, B + [0]))
    h = aa[y]
    for p in [0] + A[:-1]:
        a, b = aa[p], bb[p]
        if not b:
            b = bb[x]
        S[a] = b
        T[b] = a
        if a != h:
            J[a] = p
    return x, y, h, J, S, T


def trial(A, B, width, stats):
    """Compare every live field and payload after every elementary change."""
    n = len(A)
    x, y, h, J, S, T = encode(A, B, n)
    W = width.copy()
    word = {i: (i,) for i in A}
    code = word.copy()
    left = sum(width.values())
    while left > 0:
        assert x == A[-1] and y == B[-1]
        aw, bw = W[x], W[y]
        assert aw == width[x] and bw == width[y]
        left -= min(aw, bw)
        typ = "self" if x == y else ("left" if aw < bw else "right" if aw > bw else "tie")
        stats[typ, x == h, T[y] == h, x == T[y]] += 1
        # Reference spelling and lists. At equality **y** is retained.
        if x == y:
            del word[x], width[x]
            A.pop()
            B.pop()
        elif aw < bw:
            word[x] += word[y]
            width[y] -= aw
            A.pop()
            A.insert(A.index(y) + 1, x)
        elif bw < aw:
            word[y] = word[x] + word[y]
            width[x] -= bw
            B.pop()
            B.insert(B.index(x) + 1, y)
        else:
            word[y] = word[x] + word[y]
            del word[x], width[x]
            A.pop()
            B.pop()
            B[B.index(x)] = y
        # One shared hole. Its closure precedes the reads (spirals).
        event = (x, y, h, J[:], S[:], T[:], aw, bw)
        v = T[y]
        c = x if aw < bw else y
        J[h] = c
        if x != y:
            code[c] = code[x] + code[y]
        p = J[x] if aw <= bw else x
        q = J[v] if bw <= aw else y
        h = x if aw < bw else v
        if aw == bw:
            a = S[x]
            S[v] = a
            T[a] = v
            T[y] = x
            b = T[x]
            S[b] = y
            T[y] = b
            if x == v:
                h = 0
        elif aw < bw:
            W[y] -= aw
        else:
            W[x] -= bw
        x, y = p, q
        # Strong invariant includes every remote pointer and spelling.
        x1, y1, h1, P, R, Q = encode(A, B, n)
        assert (x, y, h) == (x1, y1, h1)
        for i in A:
            assert W[i] == width[i] and word[i] == code[i]
            assert S[i] == R[i] and T[i] == Q[i] and (h == i or J[i] == P[i]), (
                i,
                A,
                B,
                event,
                (x, y, h, J, S, T),
                (x1, y1, h1, P, R, Q),
            )
        assert left == sum(width.values())
    assert not A and not B


if __name__ == "__main__":
    stats = Counter()
    for n in range(1, 7):
        a = list(range(1, n + 1))
        limit = 3 if n <= 5 else 2
        total = 0
        for b in itertools.permutations(a):
            for w in itertools.product(range(1, limit + 1), repeat=n):
                trial(a.copy(), list(b), dict(zip(a, w)), stats)
                total += 1
        print(n, total, "cases", "cumulative steps", sum(stats.values()))
    for k in sorted(stats):
        print(k, stats[k])
