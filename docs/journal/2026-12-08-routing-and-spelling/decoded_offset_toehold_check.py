"""Decoded-offset cocycle over LF: O(x) = D(SA[x]), D = decoded length of the text prefix.
Increment on LF depends only on (L[x], pending) where pending = the byte before SA[x] is an RLE1 count.
So adjacent rows with equal labels keep their offset difference under LF (r-index toehold),
and r' = runs of (L, pending) samples suffice."""

import json
from random import Random
from itertools import groupby


def cyclic_sa(T):
    n = len(T)
    p = sorted(range(n), key=lambda i: T[i])
    r = [0] * n
    for j in range(1, n):
        r[p[j]] = r[p[j - 1]] + (T[p[j]] != T[p[j - 1]])
    k = 1
    while k < n and r[p[-1]] != n - 1:
        p.sort(key=lambda i: (r[i], r[(i + k) % n]))
        s = [0] * n
        for j in range(1, n):
            a, b = p[j - 1], p[j]
            s[b] = s[a] + ((r[a], r[(a + k) % n]) != (r[b], r[(b + k) % n]))
        r = s
        k *= 2
    return p


def fixture(kind):
    rng = Random(42)
    if kind == "hex":
        t = json.dumps(
            [
                {
                    "id": "Q" + str(i),
                    "claim": "Q"
                    + str(i % 13)
                    + "$"
                    + "".join(rng.choice("0123456789abcdef") for _ in range(32)),
                    "type": "statement",
                }
                for i in range(350)
            ],
            separators=(",", ":"),
        )
    else:  # padded ids and long runs, to exercise counts
        t = json.dumps(
            [
                {
                    "id": "Q" + str(i).zfill(9),
                    "v": "x" * rng.choice((1, 3, 4, 5, 9, 20, 60)),
                    "pad": " " * rng.choice((0, 4, 8, 13)),
                }
                for i in range(500)
            ],
            separators=(",", ":"),
        )
    return [ord(c) for c in t]


def analyse(T):
    n = len(T)
    SA = cyclic_sa(T)
    rank = [0] * n
    for x, p in enumerate(SA):
        rank[p] = x
    # linear RLE1 decode of T from idle: D[p] = decoded length of T[:p], pend[p] = T[p] is a count
    D = [0] * (n + 1)
    pend = [False] * n
    s = None
    for p, x in enumerate(T):
        if s is not None and s[1] == 4:
            pend[p] = True
            D[p + 1] = D[p] + x
            s = None
        else:
            D[p + 1] = D[p] + 1
            s = (x, s[1] + 1 if s is not None and s[0] == x else 1)
    L = [T[(p - 1) % n] for p in SA]
    lab = [(L[x], pend[SA[x] - 1] if SA[x] > 0 else None) for x in range(n)]
    r = sum(1 for _ in groupby(L))
    r2 = sum(1 for _ in groupby(lab))
    O = [D[p] for p in SA]
    LF = [rank[(p - 1) % n] for p in SA]
    ok = 0
    for x in range(n - 1):
        if lab[x] == lab[x + 1] and SA[x] > 0 and SA[x + 1] > 0:
            assert LF[x + 1] == LF[x] + 1
            assert O[x + 1] - O[x] == O[LF[x] + 1] - O[LF[x]]
            ok += 1
    return n, sum(pend), r, r2, ok


for k in ("hex", "runs"):
    n, c, r, r2, ok = analyse(fixture(k))
    print(
        f"{k}: n={n} count bytes={c} BWT runs r={r} label runs r'={r2} (+{r2 - r}); toehold pairs verified {ok}"
    )
