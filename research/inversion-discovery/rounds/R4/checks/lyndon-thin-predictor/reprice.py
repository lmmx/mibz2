"""Check of R4 lyndon-thin-predictor (ANALYSIS ONLY): re-price the realised forest-DP policy (WLO, CAP=1).
For each block: realised net at the inventor's prices, plus the counts needed to re-price the landing lookup (L)
and DP read (R) separately, and an upper bound for a two-stage policy that skips the DP read for every
non-accepted group (perfect post-lookup discrimination).  usage: reprice.py WLO NPZDIR:id,id,... [NPZDIR:ids ...]"""
import sys, csv
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
import forest_seq as F
from core import M_X1

WLO = int(sys.argv[1])
bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(F.COSTS), delimiter='\t')}
rows = []
for spec in sys.argv[2:]:
    d, ids = spec.split(':')
    for i in map(int, ids.split(',')):
        z = F.load(d, i, bands)
        t = F.run([z], (WLO, 1, 2.0, 0.0, 1))
        g = z['gated'] & (z['w'] >= WLO)
        ncot = int((g & z['cot']).sum()); npar = int((g & z['haspar']).sum())
        rows.append((i, z['m'], t['net'], t['credit'], t['ex'], t['sel'], t['gate'], t['acc'], int(g.sum()), ncot, npar,
                     z['bands'], len(z['w'])))
A = np.array([r[1:] for r in rows], float)
m = A[:, 0].sum(); sc = M_X1 / m / 1e6
print('id m net_ms_x1(blk scale)')
for r in rows:
    print(r[0], r[1], f'{r[2] * M_X1 / r[1] / 1e6:.2f}')
net, cr, ex, sel, gate, acc, ng, ncot, npar, nb, nthin = A[:, 1:].sum(0)
print(f'pooled {len(rows)} blocks, m {m:.0f}: net {net*sc:.2f} = credit {cr*sc:.2f} - ex {ex*sc:.2f} - sel {sel*sc:.2f} - gate {gate*sc:.2f}; acc {acc:.0f} gated {ng:.0f} cot {ncot:.0f} par {npar:.0f}')
print(f'x1 counts: gated {ng*M_X1/m:.0f}, lookups {ncot*M_X1/m:.0f}, DP reads {npar*M_X1/m:.0f}, bands {nb*M_X1/m:.0f}, thin {nthin*M_X1/m:.0f}')
base = net
for L, R, lab in ((2.85, 2.85, 'inventor'), (2.85, 1.15, 'DP read = MLP L2 gather (free topo order)'),
                  (4.05, 1.15, 'lookup = MLP L3 gather (450 KB table on i9), read MLP L2'),
                  (1.15, 1.15, 'both MLP L2 (UNREALISED for 450 KB table)'),
                  (1.432, 2.27, 'links[D(head)] seq read 0.282 + MLP L2 gather 1.15 on u16 D->run; dependent L2 DP read'), (1.432, 1.15, 'same, DP read independent (topo order free)'), (0.282+4.05, 2.27, 'links seq read + MLP L3 gather (u32 table); dependent DP read'), (0.564, 2.85, 'merge-join lookup (dst-sorted images FREE)'), (0.564, 1.15, 'merge-join + MLP read'),
                  (0.0, 0.0, 'lookups and reads FREE')):
    v = base + (2.85 - L) * ncot + (2.85 - R) * npar
    print(f'L={L} R={R}: net {v*sc:.2f}  ({lab})')
# two-stage UB: DP read charged only for accepted groups (perfect discrimination after lookup)
print(f'two-stage UB (DP read only for accepted, R=2.85): net <= {(base + 2.85*(npar-acc))*sc:.2f}')
