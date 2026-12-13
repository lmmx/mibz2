"""Exact excess over the two-cheapest budget for every column with exactly one c (Seat B 02:38, Next).
With one c, the largest letter, every binary word s gives a single-cycle column: the BWT of s + 'c'
(c acts as a unique sentinel), and every one-c single-cycle column arises this way. Public data are
the histogram, run counts and primary; the reader is Seat B's `decide`, unchanged.
Usage: python3 -B census.py N [N...]   (N = column length, s has length N-1)"""
import sys, time
from collections import defaultdict
from itertools import product, groupby
from pathlib import Path
from runpy import run_path
B = run_path(str(Path(__file__).resolve().parents[2] / 'exchange-seat-b/bucket-access/check.py'))
prepare, decide = B['prepare'], B['decide']


def bwt(w):
    rots = sorted(w[i:] + w[:i] for i in range(len(w)))
    return ''.join(r[-1] for r in rots)


def runs(last):
    k = {'a': 0, 'b': 0, 'c': 0}
    for ch, _ in groupby(last):
        k[ch] += 1
    return (k['a'], k['b'], k['c'])


def main():
  for n in map(int, sys.argv[1:]):
      t = time.time()
      classes = defaultdict(list)
      for bits in product('ab', repeat=n - 1):
          if 'a' not in bits or 'b' not in bits:
              continue
          last = bwt(''.join(bits) + 'c')
          data = prepare(last)
          assert data is not None
          classes[data[0], runs(last)].append((last, data[1]))
      hist, worst = defaultdict(int), (-1, None)
      for (first, K), pool in classes.items():
          base = sum(K) - max(K)
          for q in range(n):
              e = 0
              while not decide(first, pool, q, base + e):
                  e += 1
              hist[e] += 1
              if e > worst[0] or (e == worst[0] and first[q] != 'c' and worst[1][2] == 'c'):
                  worst = (e, (first, K, first[q], q, len(pool)))
      print(n, 'columns', sum(map(len, classes.values())), 'classes', sum(hist.values()),
            'by excess', dict(sorted(hist.items())), 'worst', worst, f'{time.time()-t:.0f}s', flush=True)


if __name__ == '__main__':
    main()
