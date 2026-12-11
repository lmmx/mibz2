"""Open question 2026-12-11-0440-seat-a-suffix-mirror#1. One-c columns ending in a, last b position
P >= n_a. After the b bucket is enumerated, the fewest further legal calls (records chosen with the
column known, so a lower bound for any reader) until some rank in the top a ranks [n_a - T_a, n_a)
is offered, T_a = number of a's after P. Usage: python3 -B entry.py N ..."""
import sys
from collections import Counter
from itertools import product
from pathlib import Path
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'singleton-c'))
from census import bwt, prepare
from probe import offers

for n in map(int, sys.argv[1:]):
    dist, worst = Counter(), None
    for bits in product('ab', repeat=n - 1):
        if bits[-1] != 'a' or 'b' not in bits:
            continue
        last = bwt(''.join(bits) + 'c')
        first, rec, _, _ = prepare(last)
        na = first.count('a')
        P = max(i for i, ch in enumerate(last) if ch == 'b')
        if P < na:
            continue
        top = set(range(na - sum(1 for i in range(P + 1, n) if last[i] == 'a'), na))
        read = {rec[x] for x in range(na, n - 1)}
        elig = set().union(*(offers(first, r) for r in read))
        d = 0
        while not (elig & top):
            d += 1
            new = {rec[x] for x in elig} - read
            read |= new
            for r in new:
                elig |= offers(first, r)
        dist[d] += 1
        if worst is None or d > worst[0]:
            worst = (d, last)
    print(n, 'P >= n_a columns by entry distance', dict(sorted(dist.items())), 'worst', worst, flush=True)
