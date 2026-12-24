"""R4 lyndon-thin-predictor, step 10 (ANALYSIS ONLY): forest-DP excision WITHOUT per-group chain walks.

Changed premise examined: in band space the chain of a thin run R is (first band step) + the chain of the thin run
R1 that contains its first retained landing (R's rows are a sub-interval of R1 at offset o, so they co-travel
along R1's whole chain).  A forest DP over thin runs, K(R) = 1 + K(R1), E(R) = E(R1) + o, therefore yields an
exact T5 prefix (k = R's steps up to R1's chain end; exact by the prefix law) and its G_k position for every
gated thin run at the price of ONE merge (0.282), ONE landing-run lookup and ONE DP read (X = lookup + read)
per co-travelling run -- the selected groups then need NO chain walk.  Upper bound (most favourable):
  UB(X) = sum_{O0, w in W} contrib0 - sum_{gated, w in W} (0.282 + X [kret >= 1]) - 0.282 bands - 0.175 thin runs,
contrib0 = the check's union-aware greedy with walk cost 0 (full chain l: the partial-landing continuations
beyond R1's chain end are FREE, a favourable CONDITIONAL allowance; union bookkeeping free).  s = 0 and s = 11
(elimination 3.34 steps x s ns per group, R1 check).
usage: python3 forest_free.py dump NPZDIR OUT.json id... ; python3 forest_free.py combine FIT.json HELD.json
"""
import sys
import csv
import json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import greedy, M_X1  # noqa: E402

GATE, MERGE = 0.175, 0.282
COSTS = '/home/user/mibz2/research/cost-map/results/block-costs.tsv'
SS = (0.0, 11.0)


def dump(d, out, ids):
    bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(COSTS), delimiter='\t')}
    res = {'ids': ids, 'm': 0, 'bands': 0, 'thin': 0, 'w': {}}
    for i in ids:
        z = dict(np.load(f'{d}/blk{i:03d}.npz'))
        w = z['w']
        fr = (w - 1) / w
        res['m'] += int(z['m'])
        res['bands'] += bands[i]
        res['thin'] += len(w)
        gated = ~z['pin']
        cot = z['kret'] >= 1
        for s in SS:
            acc, nr, cov, con = greedy(int(z['n']), z['cand'], z['rem'], fr, w, np.zeros(len(w)), z['GG'], z['RR'],
                                       3.38, 9.4, 23.4 + 3.34 * s, excl=z['pin'], return_contrib=True)
            cv = np.zeros(len(w))
            cv[acc] = con
            for wv in range(2, 17):
                k = (w == wv) & gated
                a = res['w'].setdefault(f'{s}|{wv}', [0.0, 0, 0, 0])
                a[0] += float(cv[k].sum())
                a[1] += int(k.sum())
                a[2] += int((k & cot).sum())
                a[3] += int((k & (cv > 0)).sum())
        print(f'block {i} done', flush=True)
    json.dump(res, open(out, 'w'))


def ub(T, s, X, W):
    v = sum(T['w'][f'{s}|{wv}'][0] - MERGE * T['w'][f'{s}|{wv}'][1] - X * T['w'][f'{s}|{wv}'][2] for wv in W)
    return v - MERGE * T['bands'] - GATE * T['thin']


def combine(ff, hf):
    F, H = json.load(open(ff)), json.load(open(hf))
    scF, scH, scP = (M_X1 / F['m'] / 1e6, M_X1 / H['m'] / 1e6, M_X1 / (F['m'] + H['m']) / 1e6)
    print(f'fit {F["ids"]} held {H["ids"]}; walk-free oracle (ms x233): ' + ', '.join(
        f's={s}: fit {sum(F["w"][f"{s}|{wv}"][0] for wv in range(2, 17)) * scF:.2f} held '
        f'{sum(H["w"][f"{s}|{wv}"][0] for wv in range(2, 17)) * scH:.2f}' for s in SS))
    print('s\tX ns\twidths (fit)\tUB fit\tUB held\tUB pooled (bar 8.05)\toracle groups pooled / co-travelling gated')
    for s in SS:
        for X in (5.7, 5.12, 4.18, 3.42, 2.85):
            W = [wv for wv in range(2, 17) if F['w'][f'{s}|{wv}'][0] > MERGE * F['w'][f'{s}|{wv}'][1] +
                 X * F['w'][f'{s}|{wv}'][2]]
            uf, uh = ub(F, s, X, W), ub(H, s, X, W)
            no = sum(F['w'][f'{s}|{wv}'][3] + H['w'][f'{s}|{wv}'][3] for wv in W)
            nc = sum(F['w'][f'{s}|{wv}'][2] + H['w'][f'{s}|{wv}'][2] for wv in W)
            print(f'{s}\t{X}\t{W[0] if W else "-"}..{W[-1] if W else "-"}\t{uf * scF:.2f}\t{uh * scH:.2f}\t'
                  f'{(uf + uh) * scP:.2f}\t{no} / {nc}')


if __name__ == '__main__':
    if sys.argv[1] == 'dump':
        dump(sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
    else:
        combine(sys.argv[2], sys.argv[3])
