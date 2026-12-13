"""Exact excess census over every first column and primary for one public run vector K.
Usage: python3 -B exact.py N KA KB KC"""
import sys
from gen import columns, excess
n, *K = map(int, sys.argv[1:5]); K = tuple(K)
best, hist = (-1, None), {}
for first, pool in sorted(columns(n, K).items()):
    for q in range(n):
        e = excess(first, pool, q, K)
        hist[e] = hist.get(e, 0) + 1
        if e > best[0]:
            best = (e, (first, q, len(pool)))
print(n, K, 'classes by excess', dict(sorted(hist.items())), 'worst', best, flush=True)
