"""R4 lyndon-thin-predictor, step 11b (ANALYSIS ONLY): forest DP (DP prefix only) with the landing run found by a
D-order merge-join (2 x 0.282 ns per gated co-travelling run, map/prices.md s5 cmp32_avx2) instead of a gather;
dst-sorted band images assumed FREE (CONDITIONAL; sorting 816,102 bands x1 at 2 radix passes x 2.85 ns would cost
4.65 ms x1).  Reads forest_dp.py dumps.  usage: python3 forest_mj.py FIT.json HELD.json"""
import sys
import json
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from forest_dp import ub, MERGE  # noqa: E402
from core import M_X1  # noqa: E402

F, H = json.load(open(sys.argv[1])), json.load(open(sys.argv[2]))
scF, scH, scP = M_X1 / F['m'] / 1e6, M_X1 / H['m'] / 1e6, M_X1 / (F['m'] + H['m']) / 1e6
print(__doc__.split('usage')[0].strip())
print('s\tlookup\tDP read\twidths\tUB fit\tUB held\tUB pooled')
for s in (0.0, 11.0):
    for look, rd in ((0.564, 2.85), (0.564, 2.27), (0.564, 7.9)):
        W = [wv for wv in range(2, 17) if F['w'][f'{s}|{wv}'][0] > MERGE * F['w'][f'{s}|{wv}'][1] +
             look * F['w'][f'{s}|{wv}'][2] + rd * F['w'][f'{s}|{wv}'][3]]
        uf, uh = ub(F, s, W, look, rd), ub(H, s, W, look, rd)
        print(f'{s}\t{look}\t{rd}\t{W[0]}..{W[-1]}\t{uf * scF:.2f}\t{uh * scH:.2f}\t{(uf + uh) * scP:.2f}')
