"""R4 RANKING-1 recount A (ANALYSIS ONLY): visit-class mix of the visits removed by the realised C-thin forest-DP
policy, and its credit at class-weighted prices.

The R4 lyndon-thin-predictor inventor and check credit every removed retained visit at the AVERAGE marginal visit
VV = 3.38 ns (chase 1.433 + spell 1.73 + wire 0.22; the spell 1.73 includes the 6.4% average long-visit share).
R2 RANKING-2 K4 found greedy4's removed visits ~80% literal / 15% inline / 3% long. This script re-runs the
inventor's realised policy (forest_seq.run, policy (6,1,2.0,0.0,1) = pol_inv.json of the R4 check) on the check's
fresh npz blocks, records the exact rows each accepted group removes (union-aware, as run() does), and classifies
them by the length of their return word in Open's tour (oracle sa, counting only):
literal = 1 B, inline = 2..16 B, long > 16 B.

Credit per removed visit (fr = (w-1)/w already applied by the policy), with prices cited:
  base   = wire 0.22 + chase 1.433                                   (map/prices.md s0 marginal visit split)
  spell  = stale model split: 1.121 per visit + 9.448 extra per long  (s3 count weights 0.493 m / 0.267 long)
         = i9 primitive: lambda per literal/inline visit (word_copy_le16 0.52 10T, i9p:4975), long visit 9.43
           (release-prices:43) in place of the per-visit share
Imports the inventor's modules read-only (run with python3 -B).  usage: python3 -B cthin_mix.py NPZDIR id ...
"""
import sys
import csv
import json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
import forest_seq as F  # noqa: E402
from core import M_X1, B  # noqa: E402

POL = (6, 1, 2.0, 0.0, 1)


def run_rows(z, b, pol=POL):
    """forest_seq.run for one block, returning the per-row removal weight (fr of the accepting group)."""
    WLO, HS, A, Bt, CAP = pol
    w = z['w']
    g = z['gated'] & (w >= WLO)
    cand = z['cand']
    gc = g[cand]
    hops, lands = z['hops'], z['lands']
    H = np.arange(1, F.HMAX + 1)[:, None]
    th = np.ceil(A * H - Bt)
    test = (H >= HS) & (H < hops[None, :]) & (lands < th)
    capev = (H >= CAP) & (H < hops[None, :])
    ev = test | capev
    anyev = ev.any(0)
    hstop = np.where(anyev, ev.argmax(0) + 1, hops)
    pos = np.arange(len(cand))
    rem = z['rows'][hstop - 1, pos]
    ut = z['cov_t'][hstop - 1, pos]
    fr = (w[cand] - 1) / w[cand]
    thr = F.C0 + F.KC * (w[cand] - 1) + (w[cand] - 1) * F.WCOPY * np.maximum(0.0, ut - F.MEANW)
    ok = gc & (F.VV * rem * fr > thr)
    order = np.flatnonzero(ok)[np.argsort(-(F.VV * rem * fr - thr)[ok], kind='stable')]
    covr = np.zeros(z['n'], bool)
    wt = np.zeros(z['n'], float)
    credit = 0.0
    RR, plo = z['RR'], z['plo']
    acc = 0
    for q in order.tolist():
        rr = RR[plo[q]:plo[q] + rem[q]]
        new = rr[~covr[rr]]
        if F.VV * len(new) * fr[q] > thr[q]:
            covr[new] = True
            wt[new] = fr[q]
            credit += F.VV * len(new) * fr[q]
            acc += 1
    return wt, credit, acc


def main(d, ids):
    bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(F.COSTS), delimiter='\t')}
    tot = dict(m=0, rem_w=0.0, lit=0.0, inl=0.0, lng=0.0, credit_vv=0.0, acc=0, all_lit=0, all_inl=0, all_lng=0)
    per = []
    for i in ids:
        z = F.load(d, i, bands)
        b = B.load(i)
        wt, credit, acc = run_rows(z, b)
        R = b.open_retained()
        rows, t, lens = b.tour(R)
        wl = np.zeros(b.n, np.int64)
        wl[rows] = lens
        sel = wt > 0
        L = wl[sel]
        W = wt[sel]
        lit = float(W[L == 1].sum()); inl = float(W[(L >= 2) & (L <= 16)].sum()); lng = float(W[L > 16].sum())
        tot['m'] += int(R.sum()); tot['rem_w'] += float(W.sum()); tot['lit'] += lit; tot['inl'] += inl
        tot['lng'] += lng; tot['credit_vv'] += credit; tot['acc'] += acc
        tot['all_lit'] += int((lens == 1).sum()); tot['all_inl'] += int(((lens >= 2) & (lens <= 16)).sum())
        tot['all_lng'] += int((lens > 16).sum())
        s = W.sum() if W.sum() else 1.0
        per.append(dict(id=i, m=int(R.sum()), acc=acc, removed_w=round(float(W.sum()), 1),
                        lit=round(lit / s, 4), inl=round(inl / s, 4), lng=round(lng / s, 4),
                        mean_wordlen=round(float((L * W).sum() / s), 2)))
        print(json.dumps(per[-1]), flush=True)
    s = tot['rem_w']
    sc = M_X1 / tot['m'] / 1e6
    mix = dict(lit=tot['lit'] / s, inl=tot['inl'] / s, lng=tot['lng'] / s)
    allm = tot['all_lit'] + tot['all_inl'] + tot['all_lng']
    out = dict(blocks=ids, m=tot['m'], accepted=tot['acc'], removed_weighted=round(s, 1),
               removed_mix={k: round(v, 4) for k, v in mix.items()},
               all_visits_mix=dict(lit=round(tot['all_lit'] / allm, 4), inl=round(tot['all_inl'] / allm, 4),
                                   lng=round(tot['all_lng'] / allm, 4)),
               credit_vv_ms_x1=round(tot['credit_vv'] * sc, 3))
    base = 0.22 + 1.433
    prices = {
        'avg_marginal_3.38 (inventor/check)': lambda: 3.38,
        'stale split (1.121/visit + 9.448/long)': lambda: base + 1.121 + mix['lng'] * 9.448,
        'lambda 0.667 (VM band top), long 9.43': lambda: base + (mix['lit'] + mix['inl']) * 0.667 + mix['lng'] * 9.43,
        'lambda 0.52 (le16 i9p:4975), long 9.43': lambda: base + (mix['lit'] + mix['inl']) * 0.52 + mix['lng'] * 9.43,
    }
    out['credit_per_removed_visit_ns'] = {k: round(f(), 3) for k, f in prices.items()}
    out['credit_ms_x1'] = {k: round(s * f() * sc, 3) for k, f in prices.items()}
    print(json.dumps(out), flush=True)


if __name__ == '__main__':
    main(sys.argv[1], [int(x) for x in sys.argv[2:]])
