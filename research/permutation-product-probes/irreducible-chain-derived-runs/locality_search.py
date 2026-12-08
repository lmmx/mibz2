#!/usr/bin/env python3
"""Registration Q4: finite locality counterexamples for the chain hit predicate.

For every binary string L of length n (each is an extended BWT) and every occurring context w with
1 <= |w| <= 2, record for each irreducible pair t whether its Lambda^-1 chain first-hits I(w)'s
interior. Two strings of the same length whose L agrees on the window [t-K, t+K+1] (the same run
letters and lengths there, so the same RLE2 symbols up to the move-to-front state on entry) but
whose t differs in hit status witness that no radius-K rule on L decides hits. Reports, per n, the
largest K with a witness and one witness pair.

With --same-counts, both strings must also have the same letter counts (the same C array, so the
same F column and bucket boundaries): the difference is then a rearrangement outside the window.

Usage: locality_search.py [max_n] [--same-counts]   (default 12)
"""

import itertools
import sys

from check_chains import lf_of, prefix


def hits(L, w):
    n = len(L)
    lf, fl, F = lf_of(L)
    k = len(w)
    rows = [i for i in range(n) if prefix(F, fl, i, k) == w]
    if not rows:
        return None
    lo, hi = rows[0], rows[-1] + 1
    out = {}
    for t in range(n - 1):
        if L[t] == L[t + 1]:
            continue
        x, hit = t, lo <= t and t + 1 < hi
        while not hit:
            y = fl[x]
            if x + 1 >= n or fl[x + 1] != y + 1 or F[x] != F[x + 1]:
                break
            x = y
            if x == t:
                break
            hit = lo <= x and x + 1 < hi
        out[t] = hit
    return out


def family(m_max):
    """Check the parametric witness abab b^m a (hit) vs abab b^(m+1) (no hit), w = aa, t = 0."""
    for m in range(1, m_max + 1):
        h1 = hits("abab" + "b" * m + "a", "aa")
        h2 = hits("abab" + "b" * (m + 1), "aa")
        assert h1[0] is True and h2[0] is False, m
    print(f"family abab b^m a / abab b^(m+1), w=aa, t=0: hit / no-hit for m=1..{m_max}")
    for m in range(1, m_max + 1):
        n = m + 5
        h1 = hits("abb" + "a" * m + "ba", "a")
        h2 = hits("bab" + "a" * m + "ba", "a")
        assert h1[n - 3] is True and h2[n - 3] is False, m
    print(f"same-counts family abb a^m ba / bab a^m ba, w=a, t=n-3: hit / no-hit for m=1..{m_max}")


def main():
    args = [a for a in sys.argv[1:] if not a.startswith("--")]
    same = "--same-counts" in sys.argv
    max_n = int(args[0]) if args else 12
    for n in range(4, max_n + 1):
        best = (-1, None)
        table = {}
        for tup in itertools.product("ab", repeat=n):
            L = "".join(tup)
            for k in (1, 2):
                for w in map("".join, itertools.product("ab", repeat=k)):
                    h = hits(L, w)
                    if h is None:
                        continue
                    for t, status in h.items():
                        for K in range(best[0] + 1, n):
                            a, b = max(0, t - K), min(n, t + K + 2)
                            key = (w, t, K, L[a:b], L.count("a") if same else None)
                            prev = table.get(key)
                            if prev is None:
                                table[key] = (status, L)
                            elif prev[0] != status:
                                if K > best[0]:
                                    best = (K, (w, t, prev[1], prev[0], L, status))
        K, wit = best
        tag = "same-counts " if same else ""
        print(f"{tag}n={n}: max window radius K with differing hit status = {K}; witness {wit}")


if __name__ == "__main__":
    if "--family" in sys.argv:
        family(200)
    else:
        main()
