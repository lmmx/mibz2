"""Check excess <= k_X + max_{Y != X} k_Y - (k1 + k2), X = F[q] (the enumerate-two-buckets bound),
on every public class with the given run-vector sum limit. Usage: python3 -B bound.py N RMAX"""
import sys
from itertools import product
from gen import columns, excess
n, rmax = map(int, sys.argv[1:3])
classes = tight = 0
for K in product(range(1, rmax), repeat=3):
    if sum(K) > min(rmax, n):
        continue
    s = sorted(K)
    for first, pool in columns(n, K).items():
        for q in range(n):
            x = 'abc'.index(first[q])
            bound = K[x] + max(K[y] for y in range(3) if y != x) - s[0] - s[1]
            e = excess(first, pool, q, K)
            assert e <= bound, (first, K, q, e, bound)
            classes += 1; tight += (e == bound and e > 0)
print(n, 'classes', classes, 'bound holds; positive and tight', tight)
