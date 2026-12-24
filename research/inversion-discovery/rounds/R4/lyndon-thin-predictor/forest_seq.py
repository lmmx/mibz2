"""R4 lyndon-thin-predictor, step 13 (ANALYSIS ONLY): REALISED continuation policies for the forest-hop DP.

Every gated thin run (w >= WLO) gets hop 1 (merge 0.282 + landing lookup 2.85 + DP read 2.85 if it has a parent):
its exact DP-prefix value.  It is then continued hop by hop (5.7 ns per hop, +2.85 when the hop does not start on
one of its landings) while landings covered after h hops >= ceil(A*h - Bt) (tested for h >= HS), up to CAP hops,
or until its chain is fully covered.  The covered prefix (exact, T5 prefix law) is a candidate; candidates are
accepted by the check's union-aware greedy (union bookkeeping FREE, a favourable CONDITIONAL allowance).
Non-candidate groups that pass the hop-1 test are charged ONE continuation hop (favourable).
usage: python3 forest_seq.py search NPZDIR OUT.json fit_ids... ; python3 forest_seq.py eval NPZDIR POL.json ids...
"""
import sys
import csv
import json
import itertools
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import M_X1, B  # noqa: E402
from forest_dp import landing, dp, GATE, MERGE, COSTS, WCOPY, MEANW  # noqa: E402

import os
LOOK, VV, KC = 2.85, 3.38, 9.4
SEL = float(os.environ.get('S_ELIM', '0'))         # elimination 3.34 steps x s ns per excised group (R1 check)
C0 = 23.4 + 3.34 * SEL
HMAX = 64
INF = 10 ** 6


def load(d, i, bands):
    z = dict(np.load(f'{d}/blk{i:03d}.npz'))
    b = B.load(i)
    st, ln, _ = b.runs()
    run_of = np.repeat(np.arange(len(st), dtype=np.int64), ln)
    t1, par = landing(b, z)
    K, k = dp(t1, par)
    kdp_run = np.zeros(len(st), np.int64)
    kdp_run[z['idx']] = k
    GG, RR, TT = z['GG'], z['RR'], z['TT']
    first = np.r_[True, (GG[1:] != GG[:-1]) | (TT[1:] != TT[:-1])]
    lg, lt, lr = GG[first], TT[first], run_of[RR[first]]
    G = len(z['w'])
    gs = np.searchsorted(lg, np.arange(G), 'left')
    ge = np.searchsorted(lg, np.arange(G), 'right')
    key = lg.astype(np.int64) * (1 << 32) + lt
    pkey = GG.astype(np.int64) * (1 << 32) + TT
    cand = z['cand']
    nc = len(cand)
    # per candidate and hop h (1..HMAX): covered step, landings covered, rows covered, extra-lookup flag
    cov_t = np.full((HMAX, nc), -1, np.int64)
    ext = np.zeros((HMAX, nc), np.int64)
    pos = np.arange(nc)
    act = pos[ge[cand] > gs[cand]]
    j = gs[cand[act]].copy()
    h = 0
    while len(act) and h < HMAX:
        kd = kdp_run[lr[j]]
        end = lt[j] + kd
        cov_t[h, act] = end
        g = cand[act]
        nxt = np.where(kd == 0, j + 1, np.searchsorted(key, g.astype(np.int64) * (1 << 32) + end, 'left'))
        alive = nxt < ge[g]
        exact = np.zeros(len(act), bool)
        exact[alive] = lt[nxt[alive]] == np.where(kd == 0, lt[np.minimum(j + 1, len(lt) - 1)], end)[alive]
        if h + 1 < HMAX:
            ext[h + 1, act[alive & ~exact]] = 1
        act, j = act[alive], nxt[alive]
        h += 1
    # after the last recorded hop the chain is covered (or HMAX reached: treat the rest as covered at HMAX)
    hops = (cov_t >= 0).sum(0)
    last = cov_t[np.maximum(hops - 1, 0), pos]
    full = np.where(ge[cand] > gs[cand], lt[np.maximum(ge[cand] - 1, 0)], 0)
    cov_t = np.where(cov_t >= 0, cov_t, last[None, :])
    cov_t[hops - 1 if True else 0, pos] = np.where(hops >= HMAX, full, cov_t[hops - 1, pos])
    lands = np.searchsorted(key, cand.astype(np.int64)[None, :] * (1 << 32) + cov_t, 'right') - gs[cand][None, :]
    rows = np.searchsorted(pkey, cand.astype(np.int64)[None, :] * (1 << 32) + cov_t, 'right') - \
        np.searchsorted(GG, cand, 'left')[None, :]
    w = z['w']
    gated = ~z['pin']
    iscand = np.zeros(G, bool)
    iscand[cand] = True
    return dict(w=w, gated=gated, cot=t1 > 0, haspar=par >= 0, K=K, cand=cand, iscand=iscand, hops=hops,
                cov_t=cov_t, ext=ext, lands=lands, rows=rows, GG=GG, RR=RR, n=int(z['n']), m=int(z['m']),
                plo=np.searchsorted(GG, cand, 'left'), bands=bands[i], pin=z['pin'], kret=z['kret'])


def run(Z, pol):
    WLO, HS, A, Bt, CAP = pol
    tot = dict(net=0.0, credit=0.0, ex=0.0, sel=0.0, cont=0.0, gate=0.0, acc=0, accO=0, cont_groups=0)
    for z in Z:
        w = z['w']
        g = z['gated'] & (w >= WLO)
        sel = MERGE * g.sum() + LOOK * (g & z['cot']).sum() + LOOK * (g & z['haspar']).sum() + MERGE * z['bands']
        cand = z['cand']
        gc = g[cand]
        hops, lands = z['hops'], z['lands']
        H = np.arange(1, HMAX + 1)[:, None]
        th = np.ceil(A * H - Bt)
        test = (H >= HS) & (H < hops[None, :]) & (lands < th)
        capev = (H >= CAP) & (H < hops[None, :])
        ev = test | capev
        anyev = ev.any(0)
        hstop = np.where(anyev, ev.argmax(0) + 1, hops)            # hops performed
        pos = np.arange(len(cand))
        rem = z['rows'][hstop - 1, pos]
        ut = z['cov_t'][hstop - 1, pos]
        extra = np.cumsum(z['ext'], 0)[hstop - 1, pos]
        cont = (2 * LOOK * (hstop - 1) + LOOK * extra) * gc
        # non-candidates passing the hop-1 test are charged one continuation hop
        nonc = g & ~z['iscand']
        pass1 = (1 >= HS) & (z['K'] < np.ceil(A * 1 - Bt))
        # ... only if its chain extends beyond the DP prefix (K_DP < kret); favourable: one hop only
        nonc_cont = 2 * LOOK * float((nonc & ~pass1 & (CAP > 1) & (z['K'] < z['kret'])).sum())
        fr = (w[cand] - 1) / w[cand]
        thr = C0 + KC * (w[cand] - 1) + (w[cand] - 1) * WCOPY * np.maximum(0.0, ut - MEANW)
        ok = gc & (VV * rem * fr > thr)
        order = np.flatnonzero(ok)[np.argsort(-(VV * rem * fr - thr)[ok], kind='stable')]
        covr = np.zeros(z['n'], bool)
        credit = 0.0
        ex = 0.0
        acc = 0
        RR, plo = z['RR'], z['plo']
        for q in order.tolist():
            rr = RR[plo[q]:plo[q] + rem[q]]
            new = rr[~covr[rr]]
            if VV * len(new) * fr[q] > thr[q]:
                covr[new] = True
                credit += VV * len(new) * fr[q]
                ex += thr[q]
                acc += 1
        gate = GATE * len(w)
        tot['credit'] += credit
        tot['ex'] += ex
        tot['sel'] += sel
        tot['cont'] += float(cont.sum()) + nonc_cont
        tot['gate'] += gate
        tot['net'] += credit - ex - sel - float(cont.sum()) - nonc_cont - gate
        tot['acc'] += acc
        tot['cont_groups'] += int(((hstop > 1) & gc).sum())
    return tot


GRID = list(itertools.product((4, 6, 8, 10, 12), (1,), (2.0, 4.0, 6.0, 8.0, 10.0, 12.0, 16.0), (0.0, 2.0, 4.0),
                            (1, 2, 3, 4, 8, INF)))


def main(mode, d, f, ids):
    bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(COSTS), delimiter='\t')}
    Z = [load(d, i, bands) for i in ids]
    mm = sum(z['m'] for z in Z)
    sc = M_X1 / mm / 1e6
    if mode == 'search':
        res = sorted(((run(Z, p)['net'] * sc, p) for p in GRID), key=lambda x: -x[0])
        print(f'forest-hop realised policies (s = {SEL}), fit {ids} (scale {M_X1 / mm:.2f}); best (WLO, HS, A, B, CAP):')
        for v, p in res[:8]:
            print(f'  {v:7.2f} ms x233  {p}')
        print(f'  worst {res[-1][0]:.2f}; policies {len(res)}')
        for cap in sorted({p[4] for _, p in res}):
            v, p = next((v, p) for v, p in res if p[4] == cap)
            print(f'  best with CAP = {cap}: {v:.2f} ms x233  {p}')
        best_cont = next(p for _, p in res if p[4] > 1)
        json.dump([list(res[0][1]), list(best_cont)], open(f, 'w'))
    else:
        for p in [tuple(x) for x in json.load(open(f))]:
            t = run(Z, p)
            print(f'(s = {SEL}) {ids} policy {p}: net {t["net"] * sc:.2f} = credit {t["credit"] * sc:.2f} - excision '
                  f'{t["ex"] * sc:.2f} - selection {t["sel"] * sc:.2f} - continuation {t["cont"] * sc:.2f} - gate '
                  f'{t["gate"] * sc:.2f} ms x233; accepted {t["acc"]}, continued {t["cont_groups"]}')


if __name__ == '__main__':
    main(sys.argv[1], sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
