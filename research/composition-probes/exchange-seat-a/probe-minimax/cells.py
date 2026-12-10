"""Cells per record set: the p-step itinerary refinement's size against r (the cost side of
larger strides). Usage: python3 -B cells.py SIGMA NMAX"""
import sys
from itertools import product
from intervals import records, one_cycle
sigma, nmax = int(sys.argv[1]), int(sys.argv[2])
print('sigma,n,r,p,columns,max_cells,mean_cells,bound_1_plus_p_r_minus_1')
for n in range(2, nmax + 1):
    acc = {}
    for L in product(range(sigma), repeat=n):
        if len(set(L)) < 2:
            continue
        for p in (1, 2, 4):
            psi, r, cell_of = records(list(L), sigma, p)
            if not one_cycle(psi):
                break
            k = len(set(cell_of))
            acc.setdefault((r, p), []).append(k)
    for (r, p), v in sorted(acc.items()):
        print(f'{sigma},{n},{r},{p},{len(v)},{max(v)},{sum(v)/len(v):.2f},{min(n, 1 + p*(r-1))}')
