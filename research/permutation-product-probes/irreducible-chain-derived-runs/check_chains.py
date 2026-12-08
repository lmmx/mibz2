#!/usr/bin/env python3
"""Exhaustive check of the irreducible-chain first-hit theorem (registration Q1, Q4).

Every string L is the (extended) BWT of a multiset of necklaces (Gessel-Reutenauer), so
enumerating all L covers primitive, non-primitive and multi-cycle blocks. For each L and each
occurring context w (1 <= |w| <= 3) we check, without assuming it, that I(w) is an interval, then
compare the direct run boundaries of the derived column L_D on I(w) with:
  (a) the per-pair characterisation (follow Lambda from the pair), and
  (b) the constructive seed walk (from every irreducible pair and straddle, walk Lambda^-1 until
      the first inner pair), requiring equal sets and no duplicate recording,
and the corollary bounds r_D - 1 <= (#irreducible) + (#straddles) and h <= LCP(tau) - |w|.

Usage: check_chains.py [binary_max_n ternary_max_n]   (defaults 14 9)
"""

import itertools
import sys


def lf_of(L):
    n = len(L)
    counts = {}
    for c in L:
        counts[c] = counts.get(c, 0) + 1
    C, acc = {}, 0
    for c in sorted(counts):
        C[c] = acc
        acc += counts[c]
    seen = {c: 0 for c in counts}
    lf = [0] * n
    for i, c in enumerate(L):
        lf[i] = C[c] + seen[c]
        seen[c] += 1
    F = sorted(L)
    fl = [0] * n
    for i in range(n):
        fl[lf[i]] = i
    return lf, fl, F


def prefix(F, fl, i, k):
    out = []
    for _ in range(k):
        out.append(F[i])
        i = fl[i]
    return "".join(out)


def lcp(F, fl, i, j, cap):
    k = 0
    while k < cap and F[i] == F[j]:
        i, j, k = fl[i], fl[j], k + 1
    return k


def check(L, stats):
    n = len(L)
    lf, fl, F = lf_of(L)
    irreducible = [L[i] != L[i + 1] for i in range(n - 1)]
    for k in (1, 2, 3):
        pre = [prefix(F, fl, i, k) for i in range(n)]
        for w in sorted(set(pre)):
            rows = [i for i in range(n) if pre[i] == w]
            lo, hi = rows[0], rows[-1] + 1
            assert rows == list(range(lo, hi)), ("I(w) not an interval", L, w)
            stats["cases"] += 1
            inI = [lo <= i < hi for i in range(n)]

            # Direct derived column: beta(i) by backward LF walk until return to I.
            beta = []
            for i in range(lo, hi):
                s, x = [], i
                while True:
                    s.append(L[x])
                    x = lf[x]
                    if inI[x]:
                        break
                beta.append("".join(s))
            direct = {i for i in range(lo, hi - 1) if beta[i - lo] != beta[i + 1 - lo]}
            r_d = len(direct) + 1

            def inner(i):
                return lo <= i and i + 1 < hi

            def straddle(i):
                return (i == lo - 1 and lo >= 1) or (i == hi - 1 and hi < n)

            # (a) per-pair characterisation, following Lambda from the pair.
            char = set()
            for i in range(lo, hi - 1):
                x, step, guard = i, 0, 0
                while True:
                    if step >= 1 and inner(x):
                        break
                    if step >= 1 and straddle(x):
                        char.add(i)
                        break
                    if irreducible[x]:
                        char.add(i)
                        break
                    x = lf[x]  # Lambda(x, x+1) = (LF x, LF x + 1)
                    step += 1
                    guard += 1
                    assert guard <= 2 * n + 2, ("Lambda walk did not stop", L, w, i)
            assert char == direct, ("characterisation", L, w, sorted(direct), sorted(char))

            # (b) constructive seed walk along Lambda^-1 (FL direction).
            seeds = [(x, "irr") for x in range(n - 1) if irreducible[x]]
            seeds += [(x, "str") for x in range(n - 1) if straddle(x)]
            found, hits = [], []
            for x0, kind in seeds:
                x, h = x0, 0
                if kind == "irr" and inner(x):
                    found.append(x)
                    hits.append((x0, 0))
                    continue
                while True:
                    y = fl[x]
                    if x + 1 >= n or fl[x + 1] != y + 1 or F[x] != F[x + 1]:
                        break  # chain starts here: no Lambda-preimage
                    x, h = y, h + 1
                    if inner(x):
                        found.append(x)
                        if kind == "irr":
                            hits.append((x0, h))
                        break
                    if straddle(x):
                        break
            assert len(found) == len(set(found)), ("duplicate", L, w)
            assert set(found) == direct, ("seed walk", L, w, sorted(direct), sorted(found))
            n_irr = sum(irreducible)
            n_str = sum(1 for x in range(n - 1) if straddle(x))
            assert r_d - 1 <= n_irr + n_str
            for x0, h in hits:
                assert h <= lcp(F, fl, x0, x0 + 1, 4 * n) - len(w), ("h > LCP - |w|", L, w, x0, h)
            stats["boundaries"] += len(direct)
            stats["from_straddle"] += len(direct) - len(hits)


def main():
    bmax = int(sys.argv[1]) if len(sys.argv) > 1 else 14
    tmax = int(sys.argv[2]) if len(sys.argv) > 2 else 9
    for alpha, nmax in (("ab", bmax), ("abc", tmax)):
        stats = {"strings": 0, "cases": 0, "boundaries": 0, "from_straddle": 0}
        for n in range(1, nmax + 1):
            for t in itertools.product(alpha, repeat=n):
                check("".join(t), stats)
                stats["strings"] += 1
        print(f"alphabet={alpha} n<={nmax}: {stats} PASS")


if __name__ == "__main__":
    main()
