"""Rational evaluation of the collision theorem and empirical counts."""

from fractions import Fraction as Q
from math import comb, factorial
import csv, sys


def bound(n, p, h, r, b=25):
    t = b + p - 32 + h
    mu = Q(n, 1 << t)
    R = (t + h - 1) // h
    cap = 1 << (p - t)
    alpha = sum(Q(1, 1 << (h * d)) for d in range(1, R))
    a = (1 << t) * mu**r / factorial(r)
    for j in range(1, r):
        a += comb(r - 1, j - 1) * mu**j / factorial(j) * (R - 1) * alpha ** (r - j - 1)
    return a / comb(cap + 1, r)


def proof():
    for h in (1, 2):
        x = bound(320000, 20, h, 19)
        print("long", h, float(x), x)
        assert x < Q(559, 100000)
        L = ((13 + h + h - 1) // h - 1) * 19
        K = 1 << (7 - h)
        s = max(
            (Q(comb(16 * l, 2), comb(K + 1, 2) * (1 << min(13 + h, h * (l // 2)))), l)
            for l in range(1, L + 1)
            if 16 * l > K
        )
        print("short", h, *s, float(s[0]))
        assert s[0] < Q(535, 1000)
    print("24 bits", float(bound(320000, 19, 1, 26, 24)))


def counts(path):
    with open(path) as f:
        a = [
            {k: int(v) for k, v in row.items()}
            for row in csv.DictReader(f, delimiter=" ")
        ]
    for p in (19, 20):
        for h in range(1, 6):
            z = [x for x in a if x["p"] == p and x["h"] == h]
            assert len(z) == 431 and sum(w["m"] for w in z) == 71778529
            print(
                p,
                h,
                "radius",
                z[0]["radius"],
                "peak",
                max(w["peak"] for w in z),
                "blocks",
                sum(w["excess"] > 0 for w in z),
                *(
                    f"{v}={sum(w[v] for w in z)}"
                    for v in ["excess", "considered", "tries", "repairs", "left"]
                ),
            )


if __name__ == "__main__":
    proof()
    if len(sys.argv) > 1:
        counts(sys.argv[1])
