"""Exact excess, open case only: one-c columns ending in a (L[n-1] = a), primary in the b bucket.
The public class still contains every one-c column with the same histogram and run counts (either
final letter), so the reader's inference is not restricted. Seat B's `decide`, unchanged.
Usage: python3 -B census.py N ..."""
import sys, time
from collections import defaultdict
from itertools import product
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'singleton-c'))
from census import bwt, runs, prepare, decide

for n in map(int, sys.argv[1:]):
    t0 = time.time()
    classes = defaultdict(list)
    for bits in product('ab', repeat=n - 1):
        if 'a' not in bits or 'b' not in bits:
            continue
        last = bwt(''.join(bits) + 'c')
        classes[''.join(sorted(last)), runs(last)].append((last, prepare(last)[1]))
    hist, worst = defaultdict(int), (-1, None)
    for (first, K), pool in classes.items():
        if not any(L[-1] == 'a' for L, _ in pool):
            continue
        base = sum(K) - max(K)
        for q in range(first.count('a'), n - 1):
            # restrict attention to primaries where some candidate ends in a (the open case)
            e = 0
            while not decide(first, pool, q, base + e):
                e += 1
            hist[e] += 1
            if e > worst[0]:
                worst = (e, (first, K, q, len(pool)))
    print(n, 'b-primary classes with a final-a candidate', sum(hist.values()), 'by excess',
          dict(sorted(hist.items())), 'worst', worst, f'{time.time()-t0:.0f}s', flush=True)
