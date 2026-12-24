"""R4 lyndon-thin-predictor, step 3 (ANALYSIS ONLY): precision / recall of run-only predictors against the oracle
sets (R1-check greedy4 and the optimal-prefix greedy, per chain-walk price).  Features: Pass-1 (w, byte, L-neighbour
widths, same-byte predecessor distance) and the first 1-3 interval steps (G_1..G_3 landing: inside one run, thin /
thick, tunnel) and walk-state predictors kret(k).  No costs here (see bound.py, cells.py, ubk.py, realise.py).
usage: python3 predict.py NPZDIR id...    (<= 8 blocks)
"""
import sys
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from bound import prep  # noqa: E402
from core import KCHK  # noqa: E402

VV = 3.38
K = list(KCHK)
ARMS = ('lf1.43', 'lf2.85', 'lf2.85p', 'lf7.9p', 'bs5.7')


def thin(z, t):
    return z['Fin'][t] & (z['ln_land'][t] <= 16)


FEATS = (
    ('w>=3 (Pass 1)', lambda z: z['w'] >= 3),
    ('w>=6 (Pass 1)', lambda z: z['w'] >= 6),
    ('w>=9 (Pass 1)', lambda z: z['w'] >= 9),
    ('w>=3 & both L-neighbours thin (Pass 1)', lambda z: (z['w'] >= 3) & (z['nb_l'] <= 16) & (z['nb_r'] <= 16)),
    ('w>=3 & same-byte predecessor <= 4 runs back (Pass 1)', lambda z: (z['w'] >= 3) & (z['dprev'] <= 4)),
    ('step1: G1 inside one run (l>=2)', lambda z: z['Fin'][1]),
    ('step1: G1 in thin run', lambda z: thin(z, 1)),
    ('step1: G1 tunnel (= whole run)', lambda z: z['Fin'][1] & (z['ln_land'][1] == z['w'])),
    ('step1: G1 in thick run', lambda z: z['Fin'][1] & (z['ln_land'][1] > 16)),
    ('w>=3 & step1 thin', lambda z: (z['w'] >= 3) & thin(z, 1)),
    ('w>=3 & steps 1,2 thin', lambda z: (z['w'] >= 3) & thin(z, 1) & thin(z, 2)),
    ('w>=3 & steps 1,2,3 thin', lambda z: (z['w'] >= 3) & thin(z, 1) & thin(z, 2) & thin(z, 3)),
    ('w>=6 & steps 1,2 thin', lambda z: (z['w'] >= 6) & thin(z, 1) & thin(z, 2)),
    ('w>=3 & kret(8)>=4 (8 steps walked)', lambda z: (z['w'] >= 3) & (z['kat'][K.index(8)] >= 4)),
    ('w>=3 & kret(16)>=8 (16 steps)', lambda z: (z['w'] >= 3) & (z['kat'][K.index(16)] >= 8)),
    ('w>=3 & kret(32)>=12 (32 steps)', lambda z: (z['w'] >= 3) & (z['kat'][K.index(32)] >= 12)),
    ('w>=6 & kret(32)>=16 (32 steps)', lambda z: (z['w'] >= 6) & (z['kat'][K.index(32)] >= 16)),
)


def main(d, ids):
    Z = [prep(d, i) for i in ids]
    print(f'blocks {ids}; thin groups (w 2-16) {sum(len(z["w"]) for z in Z)}')
    for arm in ARMS:
        npos = sum(int((z['contrib'][arm] > 0).sum()) for z in Z)
        vpos = sum(float(z['contrib'][arm].sum()) for z in Z)
        print(f'\n[{arm}] oracle groups {npos}')
        for name, fn in FEATS:
            tp = sel = 0
            vtp = 0.0
            for z in Z:
                p = fn(z) & ~z['pin']
                o = z['contrib'][arm] > 0
                tp += int((p & o).sum())
                sel += int(p.sum())
                vtp += float(z['contrib'][arm][p & o].sum())
            print(f'  {name:54s} selected {sel:6d}  precision {100 * tp / max(sel, 1):5.2f}%  recall '
                  f'{100 * tp / max(npos, 1):5.1f}%  value-recall {100 * vtp / max(vpos, 1e-9):5.1f}%')


if __name__ == '__main__':
    main(sys.argv[1], [int(x) for x in sys.argv[2:]])
