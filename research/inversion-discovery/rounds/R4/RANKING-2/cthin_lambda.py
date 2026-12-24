"""RANKING-2 (R4, skeptical ranker), ANALYSIS ONLY: re-price the R4 forest-DP C-thin realised policy with a
class-weighted removed-visit credit (R2 RANKING-2 K3/K4 premise) instead of the average marginal visit 3.38 ns.

Credit per removed retained visit (row of a landing at step t, Open word length = t - previous landing step,
previous = 0 for the first landing because G_0 is retained):
    chase 1.433 (prices.md s3 pf) + wire 0.22 (s0) + lambda (+ 9.448 if the Open word is > 16 B: long share,
    0.267 x 60.43 ms / 1,707,792, s3) -- per-byte settle is NOT credited (copies rewrite and settle the bytes).
lambda swept: 0.48 (word_copy_le16 1T, i9p:4975), 0.52 (10T), 0.67 (VM band top, reject-only), 1.121 (stale
model split 0.493 x 60.43 / m, s3).  VV = 3.38 reproduces the inventor/check (validation).
Policy fixed (W>=6, CAP=1: DP prefix only), as in checks/lyndon-thin-predictor/reprice.py; acceptance is
re-run at each credit price (favourable: re-optimised greedy).  Selection re-priced as the check did:
merge 0.282/gated + 0.282/band, lookup L per co-travelling run, DP read R per run with a parent.
usage: python3 cthin_lambda.py NPZDIR S_ELIM id id ...   (<= 8 ids; captures loaded through forest_seq.load)
"""
import sys
import csv
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
import forest_seq as F  # noqa: E402  (read-only import; S_ELIM env is not used: we pass s explicitly)
from core import M_X1  # noqa: E402

CH, WI, LONGX = 1.433, 0.22, 0.267 * 60.43e6 / 1707792
KC, WCOPY, MEANW, GATE, MERGE = 9.4, 0.0595, 99.8, 0.175, 0.282


def classes(d, i):
    z = np.load(f'{d}/blk{i:03d}.npz')
    GG, TT = z['GG'], z['TT']
    first = np.r_[True, (GG[1:] != GG[:-1]) | (TT[1:] != TT[:-1])]
    lg, lt = GG[first], TT[first]
    prev = np.r_[0, lt[:-1]]
    newg = np.r_[True, lg[1:] != lg[:-1]]
    prev[newg] = 0
    gap_l = lt - prev
    lid = np.cumsum(first) - 1
    return gap_l[lid]          # per row (aligned with RR / pkey order)


def run(z, gap, s, lam, L, R, vv=None, wlo=6):
    C0 = 23.4 + 3.34 * s
    w = z['w']
    g = z['gated'] & (w >= wlo)
    sel = MERGE * g.sum() + L * (g & z['cot']).sum() + R * (g & z['haspar']).sum() + MERGE * z['bands']
    cand = z['cand']
    gc = g[cand]
    pos = np.arange(len(cand))
    rem = z['rows'][0, pos]
    ut = z['cov_t'][0, pos]
    fr = (w[cand] - 1) / w[cand]
    thr = C0 + KC * (w[cand] - 1) + (w[cand] - 1) * WCOPY * np.maximum(0.0, ut - MEANW)
    if vv is None:
        cr = CH + WI + lam + np.where(gap > 16, LONGX, 0.0)
    else:
        cr = np.full(len(gap), vv)
    plo = z['plo']
    RR = z['RR']
    # value of each candidate's prefix rows
    csum = np.concatenate(([0.0], np.cumsum(cr)))
    val = (csum[plo + rem] - csum[plo]) * fr
    ok = gc & (val > thr)
    order = np.flatnonzero(ok)[np.argsort(-(val - thr)[ok], kind='stable')]
    covr = np.zeros(z['n'], bool)
    credit = ex = 0.0
    acc = 0
    nlit = ninl = nlong = 0
    for q in order.tolist():
        sl = slice(plo[q], plo[q] + rem[q])
        rr = RR[sl]
        keep = ~covr[rr]
        v = cr[sl][keep].sum() * fr[q]
        if v > thr[q]:
            covr[rr[keep]] = True
            credit += v
            ex += thr[q]
            acc += 1
            gq = gap[sl][keep]
            nlit += int((gq == 1).sum()); nlong += int((gq > 16).sum()); ninl += int(((gq > 1) & (gq <= 16)).sum())
    gate = GATE * len(w)
    return dict(net=credit - ex - sel - gate, credit=credit, ex=ex, sel=sel, gate=gate, acc=acc,
                lit=nlit, inl=ninl, long=nlong)


def main():
    d, s = sys.argv[1], float(sys.argv[2])
    ids = [int(x) for x in sys.argv[3:]]
    bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(F.COSTS), delimiter='\t')}
    Z, G = [], []
    for i in ids:
        Z.append(F.load(d, i, bands))
        G.append(classes(d, i))
    m = sum(z['m'] for z in Z)
    sc = M_X1 / m / 1e6
    print(f'blocks {ids} m {m} scale x1 {M_X1 / m:.2f}  s = {s}')
    prices = [('inventor L2.85/R2.85', 2.85, 2.85), ('check links+L2 gather / dep. L2 read', 1.432, 2.27),
              ('check favourable L1.432/R1.15', 1.432, 1.15), ('L3 table L4.332/R2.27', 4.332, 2.27)]
    credits = [('VV 3.38 (inventor/check)', None, 3.38), ('lambda 1.121 stale', 1.121, None),
               ('lambda 0.67 VM top', 0.67, None), ('lambda 0.52 le16 10T', 0.52, None),
               ('lambda 0.48 le16 1T', 0.48, None)]
    for lab, L, R in prices:
        for clab, lam, vv in credits:
            tot = dict(net=0.0, credit=0.0, ex=0.0, sel=0.0, gate=0.0, acc=0, lit=0, inl=0, long=0)
            for z, gp in zip(Z, G):
                t = run(z, gp, s, lam if lam is not None else 0.0, L, R, vv)
                for k in tot:
                    tot[k] += t[k]
            nv = tot['lit'] + tot['inl'] + tot['long']
            mix = f"lit {tot['lit'] / nv:.3f} inl {tot['inl'] / nv:.3f} long {tot['long'] / nv:.3f}" if nv else ''
            print(f"{lab:38s} | {clab:26s} | net {tot['net'] * sc:6.2f} = credit {tot['credit'] * sc:6.2f} - ex "
                  f"{tot['ex'] * sc:5.2f} - sel {tot['sel'] * sc:5.2f} - gate {tot['gate'] * sc:4.2f} | acc {tot['acc']} | {mix}")


if __name__ == '__main__':
    main()
