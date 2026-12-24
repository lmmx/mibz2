"""20:20Z: for a primitive word u and k >= 1, the cyclic BWT of u^k has every run width multiplied by k (so the gcd of
the run widths is a multiple of k, and equals k when the primitive column's widths are coprime), LF has exactly k
cycles, and dividing the widths by k gives the primitive exchange; and `bbaa` (the BWT of abab) has two LF cycles."""

import random, math, sys

sys.path.insert(0, "/home/claude/mibz2/docs/journal/2026-12-08-routing-and-spelling")
from rauzy_pieces import lf_of


def bwt(t):
    n = len(t)
    rot = sorted(range(n), key=lambda i: t[i:] + t[:i])
    return [t[(i - 1) % n] for i in rot]


def runs(c):
    out = []
    for x in c:
        if out and out[-1][0] == x:
            out[-1][1] += 1
        else:
            out.append([x, 1])
    return out


def cycles(p):
    seen = [False] * len(p)
    c = 0
    for i in range(len(p)):
        if not seen[i]:
            c += 1
            j = i
            while not seen[j]:
                seen[j] = True
                j = p[j]
    return c


def primitive(u):
    return all(u != u[i:] + u[:i] for i in range(1, len(u)))


rng = random.Random(3)
ok = tot = gcd_eq = 0
for _ in range(3000):
    u = "".join(rng.choice("abc") for _ in range(rng.randint(2, 9)))
    if not primitive(u):
        continue
    k = rng.randint(1, 5)
    b1 = bwt(u)
    bk = bwt(u * k)
    r1 = runs(b1)
    rk = runs(bk)
    tot += 1
    ok += (
        [(x, w * k) for x, w in r1] == [(x, w) for x, w in rk]
        and cycles(lf_of(tuple(bk))) == k
        and cycles(lf_of(tuple(b1))) == 1
    )
    gcd_eq += math.gcd(*[w for _, w in rk]) == k * math.gcd(*[w for _, w in r1])
print(
    f"{tot} primitive words u with k in 1..5: BWT(u^k) runs = BWT(u) runs with widths times k, and LF has exactly k cycles, in {ok}; gcd of widths = k * gcd(primitive widths) in {gcd_eq}"
)
print("bbaa LF cycles:", cycles(lf_of(tuple("bbaa"))), "; BWT of abab:", "".join(bwt("abab")))
