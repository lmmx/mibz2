"""Worst exact excess per (n, K) for all run vectors with r <= RMAX (one process per n).
Usage: python3 -B sweep.py N RMAX"""
import sys, time
from itertools import product
from gen import columns, excess
n, rmax = map(int, sys.argv[1:3])
for K in product(range(1, rmax), repeat=3):
    if sum(K) > rmax or sum(K) > n:
        continue
    s = sorted(K)
    if s[2] > s[0] + s[1] + 1:
        continue
    t = time.time(); best, hist = (-1, None), {}
    for first, pool in sorted(columns(n, K).items()):
        for q in range(n):
            e = excess(first, pool, q, K)
            hist[e] = hist.get(e, 0) + 1
            if e > best[0]:
                best = (e, (first, q, len(pool)))
    print(n, K, dict(sorted(hist.items())), 'worst', best, f'{time.time()-t:.0f}s', flush=True)
