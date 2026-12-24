"""Brute-force check of lpf_k (k = 1, 2, 3, n) on 400 random strings; k = n equals the LZ77 longest previous factor."""

import sys, os, random, numpy as np

HERE = os.path.dirname(os.path.abspath(__file__))
src = open(os.path.join(HERE, "k_local_sources.py")).read().split("if __name__")[0]
exec(src)


def lcp2(t, i, j):
    h = 0
    while i + h < len(t) and j + h < len(t) and t[i + h] == t[j + h]:
        h += 1
    return h


bad = 0
for trial in range(400):
    n = random.randint(2, 60)
    t = bytes(random.choice(b"ab" if trial % 2 else b"abc") for _ in range(n))
    sa = sa_doubling(t, False)
    lcp = lcp_array(t, sa)
    rk = np.empty(n, int)
    rk[sa] = np.arange(n)
    for k in (1, 2, 3, n):
        got = lpf_k(sa, lcp, k)
        for i in range(n):
            want = max(
                [
                    lcp2(t, i, int(sa[y]))
                    for y in range(max(0, rk[i] - k), min(n, rk[i] + k + 1))
                    if y != rk[i] and sa[y] < i
                ]
                + [0]
            )
            bad += int(got[i]) != want
    # k=n equals LZ77 longest previous factor
    full = lpf_k(sa, lcp, n)
    for i in range(n):
        bad += int(full[i]) != max([lcp2(t, i, j) for j in range(i)] + [0])
print("mismatches:", bad)
