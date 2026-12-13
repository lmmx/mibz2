"""Worst exact excess for listed (n, K) jobs. Usage: python3 -B one.py N:KA,KB,KC ..."""
import sys, time
from gen import columns, excess
for job in sys.argv[1:]:
    n, K = job.split(':'); n = int(n); K = tuple(map(int, K.split(',')))
    t = time.time(); best, hist = (-1, None), {}
    cols = columns(n, K)
    for first, pool in sorted(cols.items()):
        for q in range(n):
            e = excess(first, pool, q, K)
            hist[e] = hist.get(e, 0) + 1
            if e > best[0]:
                best = (e, (first, q, len(pool)))
    print(n, K, sum(map(len, cols.values())), 'columns', dict(sorted(hist.items())), 'worst', best, f'{time.time()-t:.0f}s', flush=True)
