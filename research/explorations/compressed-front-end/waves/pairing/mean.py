#!/usr/bin/env python3
"""Mean Huffman stage of a full Wikidata block, shipped and lean pair, from prices of a spread of blocks.
usage: mean.py BLOCKS PRICES   (PRICES: name region now cycles ...; ship-mI = block I alone, lean-mI = block I with the next full one)"""
import sys, numpy as np
B = [[int(x) for x in l.split()[:7]] for l in open(sys.argv[1]) if l.split() and l.split()[0].isdigit()]
full = [b for b in B if b[3] >= 3200]; at = {b[0]: k for k, b in enumerate(full)}
P = {}
for l in open(sys.argv[2]):
    f = l.split()
    if len(f) > 3 and f[2] == 'now': P[f[0], f[1]] = int(f[3])
def fit(X, y):
    X, y = np.array(X, float), np.array(y, float); c, *_ = np.linalg.lstsq(X, y, rcond=None)
    return c, np.abs(X @ c - y).max()
one = lambda b: [b[3], b[4]]                                   # symbols, literals
two = lambda a, b: [min(a[3], b[3]), abs(a[3] - b[3]), a[4] + b[4]]
ship = [(full[at[int(n[6:])]], r) for n, r in P if n.startswith('ship-m') and r == 'r6']
c, e = fit([one(b) for b, _ in ship], [P[f'ship-m{b[0]}', 'r6'] for b, _ in ship])
loop_s = np.mean([np.dot(c, one(b)) for b in full]); rest_s = np.mean([P[k] for k in P if k[0].startswith('ship-m') and k[1] == 'r1'])
print(f"shipped: loop {loop_s/1e3:.1f} k (fit {c.round(2)}, largest miss {e/1e3:.0f} k), rest {rest_s/1e3:.1f} k, stage {(loop_s+rest_s)/1e3:.1f} k; {len(ship)} blocks priced")
lean = [int(n[6:]) for n, r in P if n.startswith('lean-m') and r == 'r6']
c, e = fit([two(full[at[i]], full[at[i] + 1]) for i in lean], [P[f'lean-m{i}', 'r6'] for i in lean])
pr = [two(full[k], full[k + 1]) for k in range(0, len(full) - 1, 2)]
loop_l = np.mean([np.dot(c, x) for x in pr]) / 2
rest = {r: np.mean([P[k] for k in P if k[0].startswith('lean-m') and k[1] == r]) / 2 for r in ('r1', 'r7')}
stage = loop_l + sum(rest.values())
print(f"lean pair: loop {loop_l/1e3:.1f} k a block (fit {c.round(2)}, largest miss {e/1e3:.0f} k a pair), header {rest['r1']/1e3:.1f} k, tables {rest['r7']/1e3:.1f} k, stage {stage/1e3:.1f} k; {len(lean)} pairs priced")
d = (loop_s + rest_s - stage) / 1e3
print(f"saves {d:.0f} k a full block: {d*0.0185:.2f} ms by 0.0185 ms a thousand cycles, before the end of the file (about 0.1 ms)")
same = [i for i in lean if f'ship-m{i}' and ('ship-m%d' % i, 'r6') in P]
print("sample means, no fit: shipped loop %.1f k, lean loop %.1f k a block" % (np.mean([P[f'ship-m{i}', 'r6'] for i in same]) / 1e3, np.mean([P[f'lean-m{i}', 'r6'] for i in same]) / 2e3))
