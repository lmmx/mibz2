"""R4 lyndon-thin-predictor, step 2 (ANALYSIS ONLY): where the oracle groups are, by run-only features.
Reads the npz written by oracle.py.  usage: python3 explore.py NPZDIR ARM id [id ...]   (ARM e.g. lf_2.85_0.0)"""
import sys
import numpy as np

VV, KC = 3.38, 9.4


def load(d, i):
    return dict(np.load(f'{d}/blk{i:03d}.npz'))


def main(d, arm, ids):
    W, C, SEL, VAL, ELL, REM, KR, NBL, NBR, IN1, LN1, IN2, LN2, BY1 = ([] for _ in range(14))
    for i in ids:
        z = load(d, i)
        G = len(z['w'])
        sel = np.zeros(G, bool)
        sel[z['acc_' + arm]] = True
        W.append(z['w']); C.append(z['c']); SEL.append(sel); ELL.append(z['ell']); REM.append(z['rem'])
        KR.append(z['kret']); NBL.append(z['nb_l']); NBR.append(z['nb_r'])
        IN1.append(z['Fin'][1]); LN1.append(z['ln_land'][1]); IN2.append(z['Fin'][2]); LN2.append(z['ln_land'][2])
        BY1.append(z['by_land'][1])
    W, C, SEL, ELL, REM, KR, NBL, NBR = map(np.concatenate, (W, C, SEL, ELL, REM, KR, NBL, NBR))
    IN1, LN1, IN2, LN2, BY1 = map(np.concatenate, (IN1, LN1, IN2, LN2, BY1))
    N, S = len(W), int(SEL.sum())
    print(f'arm {arm} blocks {ids}: thin groups (w 2-16) {N}, oracle-selected {S} ({100 * S / N:.2f}%)')
    print('\n# by w: groups, selected, rate%, share of selected%, mean ell (all / selected), mean kret (all / sel)')
    for w in range(2, 17):
        k = W == w
        s = SEL & k
        print(f'w={w}\t{int(k.sum())}\t{int(s.sum())}\t{100 * s.sum() / max(k.sum(), 1):.2f}\t{100 * s.sum() / S:.1f}\t'
              f'{ELL[k].mean():.1f}/{ELL[s].mean() if s.any() else 0:.1f}\t{KR[k].mean():.2f}/{KR[s].mean() if s.any() else 0:.2f}')
    print('\n# by byte c (top 25 by selected count): byte, groups, selected, rate%')
    cs = np.bincount(C[SEL], minlength=256)
    ca = np.bincount(C, minlength=256)
    for c in np.argsort(-cs)[:25]:
        ch = chr(c) if 32 <= c < 127 else f'\\x{c:02x}'
        print(f'{c}\t{ch!r}\t{ca[c]}\t{cs[c]}\t{100 * cs[c] / max(ca[c], 1):.2f}')
    print('\n# step-1 landing (run-only after one interval step): l>=2 / landing thin / landing thick')
    t1 = IN1 & (LN1 <= 16)
    k1 = IN1 & (LN1 > 16)
    for name, k in (('l=1 (G_1 straddles)', ~IN1), ('G_1 in thin run', t1), ('G_1 in thick run', k1),
                    ('G_1 tunnel (= whole run)', IN1 & (LN1 == W))):
        print(f'{name}\t{int(k.sum())}\t{int((SEL & k).sum())}\trate {100 * (SEL & k).sum() / max(k.sum(), 1):.2f}%'
              f'\tshare of selected {100 * (SEL & k).sum() / S:.1f}%')
    print('\n# step-2 (two interval steps)')
    t2 = IN1 & IN2 & (LN2 <= 16)
    for name, k in (('thin,thin', t1 & IN2 & (LN2 <= 16)), ('thin,thick', t1 & IN2 & (LN2 > 16)),
                    ('thick,thin', k1 & IN2 & (LN2 <= 16)), ('thick,thick', k1 & IN2 & (LN2 > 16)),
                    ('l=2', IN1 & ~IN2)):
        print(f'{name}\t{int(k.sum())}\t{int((SEL & k).sum())}\trate {100 * (SEL & k).sum() / max(k.sum(), 1):.2f}%'
              f'\tshare of selected {100 * (SEL & k).sum() / S:.1f}%')
    print('\n# L-neighbour widths (free in Pass 1): both neighbours thin / one thick / both thick')
    for name, k in (('both nb thin', (NBL <= 16) & (NBR <= 16)), ('one nb thick', (NBL > 16) ^ (NBR > 16)),
                    ('both nb thick', (NBL > 16) & (NBR > 16))):
        print(f'{name}\t{int(k.sum())}\t{int((SEL & k).sum())}\trate {100 * (SEL & k).sum() / max(k.sum(), 1):.2f}%'
              f'\tshare {100 * (SEL & k).sum() / S:.1f}%')
    print('\n# chain length l distribution: all groups vs selected (percentiles 10/50/90/99, mean)')
    for name, k in (('all', np.ones(N, bool)), ('selected', SEL)):
        e = ELL[k]
        print(f'{name}\t' + '/'.join(str(int(np.percentile(e, q))) for q in (10, 50, 90, 99)) + f'\tmean {e.mean():.1f}'
              f'\tsum {int(e.sum())}')


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2], [int(x) for x in sys.argv[3:]])
