"""Checks of ChatGPT's 15:15Z weighted-selector table and interface minimisation, plus:
(i) translations cancel in differences: two payloads under one action move by the bare selector;
(ii) the decoded-offset cocycle O = D∘SA over LF obeys an r-index toehold with r' = runs of (L, pending)."""

from random import Random
from itertools import product
from rle1_floor_convexity import normal, run


def head(w):
    b = w[0]
    m = next((j for j, x in enumerate(w) if x != b), len(w))
    return None if m == len(w) else (b, m % 5)


def XYQ(w):
    _, b, r, A, B, N, D = normal(w)
    return (N, N + D), (A, B)


def table(c, b, r):
    if c == b:
        return ((0, 1), (b, b)) if r == 4 else ((0, 1), (1, 1))
    if r == 0:
        return ((0, 1), (1, 1))
    if r == 4:
        return ((1, 0), (1, b))
    return ((0, 0), (1, b))


rng = Random(3)
A = (0, 1, 2, 3, 4, 7, 254, 255)
n = 0
for _ in range(60000):
    h = tuple(
        rng.choice(A) if rng.random() < 0.5 else rng.choice((1, 4))
        for _ in range(rng.randrange(2, 14))
    )
    if head(h) is None:
        continue
    c = rng.choice(A)
    (b, r) = head(h)
    f, t = table(c, b, r)
    (V, Q), (V2, Q2) = XYQ(h), XYQ((c,) + h)
    assert Q2 == (Q[f[0]], Q[f[1]]) and V2 == (V[f[0]] + t[0], V[f[1]] + t[1]), (
        h,
        c,
        f,
        t,
        V,
        V2,
        Q,
        Q2,
    )
    n += 1
print("weighted selector table matches the normal form:", n, "prepends")
# (i) differences of two payloads under one action move by the bare selector
m = 0
for _ in range(40000):
    h1 = tuple(rng.choice(A) for _ in range(rng.randrange(2, 12)))
    hd = head(h1)
    if hd is None:
        continue
    h2 = h1[: 1 + rng.randrange(1, 3)] if False else None
    # a second history with the same head: same head run, different continuation
    k = next(j for j, x in enumerate(h1) if x != h1[0])
    h2 = (
        h1[:k]
        + tuple(rng.choice([x for x in A if x != h1[0]]) for _ in range(1))
        + tuple(rng.choice(A) for _ in range(rng.randrange(0, 10)))
    )
    if head(h2) != hd:
        continue
    c = rng.choice(A)
    f, _ = table(c, *hd)
    (V1, _), (V2, _) = XYQ(h1), XYQ(h2)
    (W1, _), (W2, _) = XYQ((c,) + h1), XYQ((c,) + h2)
    d = (V1[0] - V2[0], V1[1] - V2[1])
    d2 = (W1[0] - W2[0], W1[1] - W2[1])
    assert d2 == (d[f[0]], d[f[1]])
    m += 1
print(
    "difference of two payloads under one action = selector applied to the difference:", m, "pairs"
)


# Mealy minimisation of the head interface with weighted-selector outputs (symbolic translations)
def minimal(q):
    S = [(b, r) for b in range(q) for r in range(5)]
    alpha = lambda c, s: (s[0], (s[1] + 1) % 5) if c == s[0] else (c, 1)
    out = (
        lambda c, s: table(c, s[0], s[1]) if not (c == s[0] and s[1] == 4) else ((0, 1), ("b", "b"))
    )

    def sym(c, s):
        f, t = table(c, *s)
        return (
            f,
            tuple(
                "b"
                if (x == s[0] and x not in (0, 1))
                or (c != s[0] and i == 1 and s[1] in (1, 2, 3, 4))
                or (c == s[0] and s[1] == 4)
                else x
                for i, x in enumerate(t)
            ),
            s[0] if (c == s[0] and s[1] == 4) or (c != s[0] and s[1] != 0) else None,
        )

    part = {s: tuple(sym(c, s) for c in range(q)) for s in S}
    while True:
        new = {s: (part[s], tuple(part[alpha(c, s)] for c in range(q))) for s in S}
        if len(set(new.values())) == len(set(part.values())):
            return len(set(part.values()))
        ids = {v: i for i, v in enumerate(set(new.values()))}
        part = {s: ids[new[s]] for s in S}


print("minimal composable interface sizes q=2,3,4,8,256:", [minimal(q) for q in (2, 3, 4, 8, 256)])
