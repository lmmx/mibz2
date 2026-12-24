"""R4 lyndon-thin-predictor, step 8 (ANALYSIS ONLY): UB_k, the upper bound when a policy discriminates PERFECTLY
after k walk steps (k = 1 is bound.py's UB).  Every gated non-oracle group costs min(k, l) LF steps x PC ('lf'
arms) or 2.85 x (2 min(k, kret) + [kret < k]) lookups ('bs', k band steps); oracle groups are credited their full
oracle contribution (greedy or optimal-prefix greedy).  Gate = widths, chosen on fit blocks.
usage: python3 ubk.py dump NPZDIR OUT.json id...   ;   python3 ubk.py combine FIT.json HELD.json
"""
import sys
import json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from bound import prep, GATE_NS  # noqa: E402
from core import KCHK, M_X1  # noqa: E402

KS = (1, 2, 4, 8, 16, 32)
ARMS = {'lf1.43': 1.43, 'lf1.43p': 1.43, 'lf2.85': 2.85, 'lf2.85p': 2.85, 'lf5.4p': 5.4, 'lf7.9p': 7.9, 'bs5.7': None}
LOOK = 2.85


def dump(d, out, ids):
    res = {'m': 0, 'nthin': 0, 'ids': ids}
    for i in ids:
        z = prep(d, i)
        res['m'] += int(z['m'])
        res['nthin'] += len(z['w'])
        w, ell, kret = z['w'], z['ell'], z['kret']
        gated = ~z['pin']
        for arm, pc in ARMS.items():
            cv = z['contrib'][arm]
            o = cv > 0
            for k in KS:
                if pc is not None:
                    cost = pc * np.minimum(k, ell)
                else:
                    kk = np.minimum(k, kret)
                    cost = LOOK * (2 * kk + (kret < k))
                for wv in range(2, 17):
                    sel = (w == wv) & gated
                    key = f'{arm}|{k}|{wv}'
                    a = res.setdefault(key, [0.0, 0.0])
                    a[0] += float(cv[sel & o].sum())
                    a[1] += float(cost[sel & ~o].sum())
    json.dump(res, open(out, 'w'))
    print('dumped', ids, '->', out)


def combine(fitf, heldf):
    F = json.load(open(fitf))
    H = json.load(open(heldf))
    scF, scH = M_X1 / F['m'] / 1e6, M_X1 / H['m'] / 1e6
    print(f'fit {F["ids"]} -> held {H["ids"]}; UB_k ms x233 (fit-chosen widths; gate {GATE_NS} ns per thin run)')
    print('arm\t' + '\t'.join(f'k={k}' for k in KS) + '\t(held oracle)')
    for arm in ARMS:
        row = []
        for k in KS:
            S = [wv for wv in range(2, 17) if F[f'{arm}|{k}|{wv}'][0] > F[f'{arm}|{k}|{wv}'][1]]
            v = sum(H[f'{arm}|{k}|{wv}'][0] - H[f'{arm}|{k}|{wv}'][1] for wv in S) - GATE_NS * H['nthin']
            row.append(f'{v * scH:.2f} [{min(S) if S else "-"}..]')
        orc = sum(H[f'{arm}|1|{wv}'][0] for wv in range(2, 17)) * scH
        print(f'{arm}\t' + '\t'.join(row) + f'\t{orc:.2f}')


if __name__ == '__main__':
    if sys.argv[1] == 'dump':
        dump(sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
    else:
        combine(sys.argv[2], sys.argv[3])
