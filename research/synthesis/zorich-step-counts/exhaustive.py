"""T21 exhaustive small cases: every composition of n into d positive lengths and every bottom order,
regular cuts merged first. Reports the maximum Zorich count and phase count per reduced d, against d log2 n,
and the maximisers. usage: exhaustive.py D N [N ...]"""
import json, sys
from itertools import combinations, permutations
from math import log2
from zorich import measure

d = int(sys.argv[1])
for n in map(int, sys.argv[2:]):
    best = {}
    for cuts in combinations(range(1, n), d - 1):
        lengths = [b - a for a, b in zip((0,) + cuts, cuts + (n,))]
        for bottom in permutations(range(d)):
            s = measure(lengths, list(range(d)), list(bottom))
            k = s['d']
            if k < 2:
                continue
            for key in ('zorich', 'phases'):
                if s[key] > best.get((k, key), (-1,))[0]:
                    best[(k, key)] = (s[key], lengths, bottom)
    for (k, key), (v, lengths, bottom) in sorted(best.items()):
        print(json.dumps(dict(d_in=d, n=n, d=k, stat=key, max=v, per_dlog=v / (k * log2(n)),
                              lengths=lengths, bottom=bottom)), flush=True)
