"""On the synthetic JSON fixture (as in decision_code_geometry.py):
(1) right-stable head = static label of the CURRENT row, spine-structured in forward BWT order;
    left-stable tail = static label of the ORIGIN row, spine-structured in REVERSE-text order.
(2) the RLE1 payload update on the step x -> LF(x) is selected by the static row label (L[x], band(x)):
    the whole evaluation is an interval-constant cocycle over the LF interval exchange."""

import json
from random import Random
from itertools import groupby
from collections import defaultdict
from rle1_floor_convexity import normal

rng = Random(42)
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
T = [ord(ch) for ch in t]
n = len(T)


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


SA = cyclic_sa(T)  # rows in forward suffix order
R = T[::-1]
SAr = cyclic_sa(R)  # reverse text: position p of T is n-1-p of R
runs = lambda ks: sum(1 for _ in groupby(ks))


def fwd_head(p):  # run of T[p] going forward (current-row, right-stable)
    m = 1
    while m < 64 and T[(p + m) % n] == T[p]:
        m += 1
    return m


def bwd_tail(p):  # run of T[p] going backward (origin, left-stable)
    m = 1
    while m < 64 and T[(p - m) % n] == T[p]:
        m += 1
    return m


head_fwd = [(T[p], fwd_head(p) % 5) for p in SA]
tail_fwd = [(T[p], bwd_tail(p) % 5) for p in SA]
tail_rev = [(T[n - 1 - q], bwd_tail(n - 1 - q) % 5) for q in SAr]
head_rev = [(T[n - 1 - q], fwd_head(n - 1 - q) % 5) for q in SAr]
print(f"n={n}  head runs: forward order {runs(head_fwd)}, reverse order {runs(head_rev)}")
print(f"       tail runs: forward order {runs(tail_fwd)}, reverse order {runs(tail_rev)}")
# (2) the cascade over the BWT
L = [T[(p - 1) % n] for p in SA]
F = [T[p] for p in SA]
band = [(F[x], fwd_head(SA[x])) for x in range(n)]
r = runs(L)
pieces = runs([(L[x], band[x][0], band[x][1] % 5) for x in range(n)])
act = defaultdict(dict)
checks = 0
for x in range(n):
    p = SA[x]
    for d in range(2, 13):
        h = tuple(T[(p + i) % n] for i in range(d))
        if band[x][1] >= d:
            continue  # homogeneous history: still on the spine
        key = (L[x], band[x][0], band[x][1] % 5)
        r0 = normal(h)[3:]
        r1 = normal((L[x],) + h)[3:]
        assert act[key].setdefault(r0, r1) == r1, (x, d, key)
        checks += 1
print(f"BWT runs r={r}; pieces of the label (L[x], F[x], m(x) mod 5): {pieces}; keys {len(act)}")
print(
    f"payload update on x->LF(x) is a function of (label(x), payload): {checks} (row, depth) checks, 0 failures"
)
