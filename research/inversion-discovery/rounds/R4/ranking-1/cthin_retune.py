"""R4 RANKING-1 recount A2 (ANALYSIS ONLY): the realised C-thin forest-DP policy with a class-weighted credit, and a
REALISABLE re-tune (uniform acceptance credit VV_acc, since a decoder does not know removed words' lengths before
spelling; per-row class prices are used only to SCORE the accepted set, never to select it).

Policy family: forest_seq (6,1,2.0,0.0,1) = the R4 check's pol_inv.json (hop 1 only, CAP 1; continuation 0).
Selection repriced as the R4 check's catalogue row: landing lookup L = 1.432 (links seq read 0.282 + MLP L2 gather
1.15 on a u16 D->run table, i9p:4961 class), DP read R = 2.27 (l2 dependent hop, i9p:4912); inventor L = R = 2.85.
Per-removed-row credit bases (fr of the accepting group applied):
  avg    3.38 for every row (inventor / check)
  stale  1.653 (chase 1.433 + wire 0.22, s0) + 1.121 per visit + 9.448 per long word   (s3 count weights)
  l067   1.653 + 0.667 per literal/inline + 9.43 per long (VM band top used by R2 RANKING-2 K4; release-prices:43)
  l052   1.653 + 0.52 per literal/inline (word_copy_le16 10T, i9p:4975) + 9.43 per long
Excision C0 = 23.4 + 3.34 s, s in {0, 5.5}; KC 9.4 per extra member; WCOPY as forest_dp.  Table build NOT included
(R4 check estimate ~1 ms x1; subtract).  usage: python3 -B cthin_retune.py NPZDIR id ...
"""
import sys
import csv
import json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
import forest_seq as F  # noqa: E402
from core import M_X1, B  # noqa: E402

WLO = 6
BASES = ('avg', 'stale', 'l067', 'l052')


def row_price(lens):
    lng = lens > 16
    return {'avg': np.full(len(lens), 3.38),
            'stale': 1.653 + 1.121 + np.where(lng, 9.448, 0.0),
            'l067': 1.653 + np.where(lng, 9.43, 0.667),
            'l052': 1.653 + np.where(lng, 9.43, 0.52)}


def block_eval(z, wl, vv_acc, s):
    C0 = 23.4 + 3.34 * s
    w = z['w']
    g = z['gated'] & (w >= WLO)
    cand = z['cand']
    gc = g[cand]
    pos = np.arange(len(cand))
    hops = z['hops']
    hstop = np.where(hops > 1, 1, hops)        # CAP = 1: hop 1 only
    hstop = np.maximum(hstop, 1)
    rem = z['rows'][hstop - 1, pos]
    ut = z['cov_t'][hstop - 1, pos]
    fr = (w[cand] - 1) / w[cand]
    thr = C0 + F.KC * (w[cand] - 1) + (w[cand] - 1) * F.WCOPY * np.maximum(0.0, ut - F.MEANW)
    ok = gc & (vv_acc * rem * fr > thr)
    order = np.flatnonzero(ok)[np.argsort(-(vv_acc * rem * fr - thr)[ok], kind='stable')]
    covr = np.zeros(z['n'], bool)
    RR, plo = z['RR'], z['plo']
    wt = np.zeros(z['n'], float)
    ex = 0.0
    acc = 0
    for q in order.tolist():
        rr = RR[plo[q]:plo[q] + rem[q]]
        new = rr[~covr[rr]]
        if vv_acc * len(new) * fr[q] > thr[q]:
            covr[new] = True
            wt[new] = fr[q]
            ex += thr[q]
            acc += 1
    sel_rows = np.flatnonzero(wt > 0)
    pr = row_price(wl[sel_rows])
    credit = {k: float((pr[k] * wt[sel_rows]).sum()) for k in BASES}
    ncot = int((g & z['cot']).sum())
    npar = int((g & z['haspar']).sum())
    merge = F.MERGE * (g.sum() + z['bands'])
    sel_inv = merge + 2.85 * ncot + 2.85 * npar
    sel_cat = merge + 1.432 * ncot + 2.27 * npar
    gate = F.GATE * len(w)
    return dict(credit=credit, ex=ex, sel_inv=sel_inv, sel_cat=sel_cat, gate=gate, acc=acc,
                removed=float(wt.sum()))


def main(d, ids):
    bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(F.COSTS), delimiter='\t')}
    Z = []
    mm = 0
    for i in ids:
        z = F.load(d, i, bands)
        b = B.load(i)
        R = b.open_retained()
        rows, t, lens = b.tour(R)
        wl = np.zeros(b.n, np.int64)
        wl[rows] = lens
        Z.append((z, wl))
        mm += int(R.sum())
    sc = M_X1 / mm / 1e6
    out = []
    for s in (0.0, 5.5):
        for vv_acc in (3.38, 3.12, 2.64, 2.50, 2.20):
            tot = dict(ex=0.0, sel_inv=0.0, sel_cat=0.0, gate=0.0, acc=0, removed=0.0, **{f'cr_{k}': 0.0 for k in BASES})
            for z, wl in Z:
                e = block_eval(z, wl, vv_acc, s)
                for k in BASES:
                    tot[f'cr_{k}'] += e['credit'][k]
                for k in ('ex', 'sel_inv', 'sel_cat', 'gate', 'acc', 'removed'):
                    tot[k] += e[k]
            rec = dict(s=s, vv_acc=vv_acc, acc=tot['acc'], removed_x1=round(tot['removed'] * M_X1 / mm),
                       ex=round(tot['ex'] * sc, 3), sel_inv=round(tot['sel_inv'] * sc, 3),
                       sel_cat=round(tot['sel_cat'] * sc, 3), gate=round(tot['gate'] * sc, 3))
            for k in BASES:
                cr = tot[f'cr_{k}'] * sc
                rec[f'credit_{k}'] = round(cr, 3)
                rec[f'net_cat_{k}'] = round(cr - rec['ex'] - rec['sel_cat'] - rec['gate'], 3)
                rec[f'net_inv_{k}'] = round(cr - rec['ex'] - rec['sel_inv'] - rec['gate'], 3)
            out.append(rec)
            print(json.dumps(rec), flush=True)
    print(json.dumps(dict(blocks=ids, m=mm, scale=round(M_X1 / mm, 3))))


if __name__ == '__main__':
    main(sys.argv[1], [int(x) for x in sys.argv[2:]])
