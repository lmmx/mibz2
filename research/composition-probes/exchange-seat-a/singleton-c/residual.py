"""After the reader knows every position of one letter X in a one-c column, how many columns stay
consistent (same X positions, same public run counts, single cycle)? Usage: python3 -B residual.py N..."""
import sys
from itertools import product
from census import bwt, runs
from collections import Counter


def single_cycle(last):
    psi = sorted(range(len(last)), key=last.__getitem__)
    x, seen = 0, 1
    x = psi[0]
    while x != 0:
        x = psi[x]; seen += 1
    return seen == len(last)


for n in map(int, sys.argv[1:]):
    worst = {}
    dist = {'a': Counter(), 'b': Counter()}
    for bits in product('ab', repeat=n - 1):
        if 'a' not in bits or 'b' not in bits:
            continue
        last = bwt(''.join(bits) + 'c')
        K = runs(last)
        for X, Y in (('a', 'b'), ('b', 'a')):
            alts = 0
            for p in range(n):
                if last[p] == X:
                    continue
                cand = ''.join(X if ch == X else ('c' if i == p else Y) for i, ch in enumerate(last))
                if runs(cand) == K and single_cycle(cand):
                    alts += 1
            dist[X][alts] += 1
            if alts > worst.get(X, (0,))[0]:
                worst[X] = (alts, last)
    print(n, {X: dict(sorted(d.items())) for X, d in dist.items()}, worst, flush=True)
