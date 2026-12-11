"""On Seat C's de Bruijn lift families (orders 3, 4), the exact minimax for every primary, grouped by
bucket. The family is a subset of the public class, so each value is a lower bound on that class's
excess. Usage: python3 -B other_primaries.py"""
from check import debruijn_bwts, lift, prepare, decide, runs
for d in (3, 4):
    fam = [lift(U) for U in debruijn_bwts(d)]
    data = [prepare(L) for L in fam]
    first = data[0][0]; K = runs(fam[0]); base = sum(K) - max(K)
    pool = [(L, p[1]) for L, p in zip(fam, data)]
    worst = {}
    for q in range(len(first)):
        e = 0
        while not decide(first, pool, q, base + e):
            e += 1
        z = first[q]
        if e > worst.get(z, (-1,))[0]:
            worst[z] = (e, q)
    print(f'order {d}: K={K}, budget {base}; worst family excess by primary bucket (excess, q): {worst}')
