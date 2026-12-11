"""Checks the two facts behind the a-primary strategy on every one-c column of the given lengths:
(1) if L ends in a b-run of length len, then L[n-1-len] = 'a' (never c), and the record at rank
n-1-len is the last b record, whose translated interval reaches position n-1 (the c rank);
(2) |k_a - k_b| <= 2. Usage: python3 -B lemma.py N ..."""
import sys
from itertools import product
from census import bwt, runs, prepare
for n in map(int, sys.argv[1:]):
    checked = ends_b = 0
    for bits in product('ab', repeat=n - 1):
        if 'a' not in bits or 'b' not in bits:
            continue
        last = bwt(''.join(bits) + 'c'); checked += 1
        ka, kb, kc = runs(last)
        assert kc == 1 and abs(ka - kb) <= 2
        if last[-1] == 'b':
            ends_b += 1
            ln = len(last) - len(last.rstrip('b'))
            x = n - 1 - ln
            assert last[x] == 'a', last
            lo, hi, t = prepare(last)[1][x]
            assert (lo, hi, t) == (x, n - 1, n - ln), (last, lo, hi, t)
    print(n, 'columns', checked, 'ending in b', ends_b, 'both facts hold')
