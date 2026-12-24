"""R4 lyndon-thin-predictor, step 12 (ANALYSIS ONLY): forest DP WITH continuation hops.

A candidate group R's chain is covered by DP segments: at a retained landing inside run r, R's interval is a
sub-interval of r and co-travels along r's DP prefix (k_DP(r) LF steps, forest_dp.py) for free; at the end of that
prefix (or at once if k_DP(r) = 0) R needs one more hop: a landing-run lookup and a DP read (2.85 + 2.85 ns, P9.3
realised events; +2.85 for an I->band lookup when the hop does not start on one of R's landings).  hops(R) = number
of segments needed to reach R's LAST retained landing (excision prefix k = that step: every visit of the chain is
credited).  Hop 1 is the selection DP every gated run pays (merge 0.282 + lookup + DP read); hops 2.. are charged
to the groups that are continued.  UB_hops = PERFECT choice of the continued groups (only those the walk-free
greedy accepts, with their hop cost inside the acceptance test).
usage: python3 forest_hops.py dump NPZDIR OUT.json id... ; python3 forest_hops.py combine FIT.json HELD.json
"""
import sys
import csv
import json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import greedy, M_X1, B  # noqa: E402
from forest_dp import landing, dp, GATE, MERGE, COSTS, WCOPY, MEANW  # noqa: E402

LOOK = 2.85
SS = (0.0, 11.0)


def hops_of(b, z, kdp_group):
    st, ln, _ = b.runs()
    run_of = np.repeat(np.arange(len(st), dtype=np.int64), ln)
    kdp_run = np.zeros(len(st), np.int64)
    kdp_run[z['idx']] = kdp_group
    GG, RR, TT = z['GG'], z['RR'], z['TT']
    # landings = distinct (group, step) pairs, in group / step order; first row of each landing gives its run
    first = np.r_[True, (GG[1:] != GG[:-1]) | (TT[1:] != TT[:-1])]
    lg, lt, lr = GG[first], TT[first], run_of[RR[first]]
    G = len(z['w'])
    gs = np.searchsorted(lg, np.arange(G), 'left')
    ge = np.searchsorted(lg, np.arange(G), 'right')
    hops = np.zeros(G, np.int64)
    extra = np.zeros(G, np.int64)                   # hops not starting on one of R's landings (+1 lookup)
    last_t = np.zeros(G, np.int64)
    has = ge > gs
    last_t[has] = lt[ge[has] - 1]
    act = np.flatnonzero(has)
    j = gs[act].copy()
    hops[act] = 1
    while len(act):
        tgt = lt[j] + kdp_run[lr[j]]
        z0 = kdp_run[lr[j]] == 0
        # next landing index: first landing with step >= tgt (k_DP > 0) or the next landing (k_DP = 0)
        nxt = np.where(z0, j + 1, 0)
        nz = ~z0
        if nz.any():
            a = act[nz]
            # per-group searchsorted: landing steps are sorted inside each group's range
            off = np.array([np.searchsorted(lt[gs[g]:ge[g]], t, 'left') for g, t in zip(a.tolist(), tgt[nz].tolist())],
                           np.int64) if len(a) < 2000 else None
            if off is None:
                key = lg.astype(np.int64) * (1 << 32) + lt
                off = np.searchsorted(key, a.astype(np.int64) * (1 << 32) + tgt[nz], 'left') - gs[a]
            nxt[nz] = gs[a] + off
            miss = nxt[nz] < ge[a]
            hit_exact = np.zeros(int(nz.sum()), bool)
            hit_exact[miss] = lt[nxt[nz][miss]] == tgt[nz][miss]
            ex = np.zeros(len(act), bool)
            ex[np.flatnonzero(nz)] = ~hit_exact
        else:
            ex = np.zeros(len(act), bool)
        done = nxt >= ge[act]
        keep = ~done
        hops[act[keep]] += 1
        extra[act[keep & ex]] += 1
        act, j = act[keep], nxt[keep]
    return hops, extra, last_t


def dump(d, out, ids):
    bands = {int(r['block']): int(r['bands']) for r in csv.DictReader(open(COSTS), delimiter='\t')}
    res = {'ids': ids, 'm': 0, 'bands': 0, 'thin': 0, 'w': {}, 'stats': {}}
    for i in ids:
        z = dict(np.load(f'{d}/blk{i:03d}.npz'))
        b = B.load(i)
        w = z['w']
        fr = (w - 1) / w
        t1, par = landing(b, z)
        K, k = dp(t1, par)
        hops, extra, last_t = hops_of(b, z, k)
        cont = LOOK * (2 * np.maximum(hops - 1, 0) + extra)                 # continuation hops beyond hop 1
        copy = (w - 1) * WCOPY * np.maximum(0.0, last_t - MEANW)
        res['m'] += int(z['m'])
        res['bands'] += bands[i]
        res['thin'] += len(w)
        gated = ~z['pin']
        cot = t1 > 0
        haspar = par >= 0
        cand = z['cand']
        for s in SS:
            acc, nr, cov, con = greedy(int(z['n']), cand, z['rem'], fr, w, cont + copy, z['GG'], z['RR'], 3.38, 9.4,
                                       23.4 + 3.34 * s, excl=z['pin'], return_contrib=True)
            cv = np.zeros(len(w))
            cv[acc] = con
            stt = res['stats'].setdefault(str(s), [0, 0.0, 0.0, 0.0])
            stt[0] += len(acc)
            stt[1] += float(hops[acc].sum())
            stt[2] += float(z['kret'][acc].sum())
            stt[3] += float(cont[acc].sum())
            for wv in range(2, 17):
                g = (w == wv) & gated
                a = res['w'].setdefault(f'{s}|{wv}', [0.0, 0, 0, 0, 0])
                a[0] += float(cv[g].sum())
                a[1] += int(g.sum())
                a[2] += int((g & cot).sum())
                a[3] += int((g & haspar).sum())
                a[4] += int((g & (cv > 0)).sum())
        c = cand[~z['pin'][cand]]
        print(f'block {i}: candidates {len(c)}, mean hops {hops[c].mean():.2f} (mean kret {z["kret"][c].mean():.1f}), '
              f'hops quantiles 50/90/99 {np.percentile(hops[c], [50, 90, 99]).tolist()}', flush=True)
    json.dump(res, open(out, 'w'))


def combine(ff, hf):
    from forest_dp import ub
    F, H = json.load(open(ff)), json.load(open(hf))
    scF, scH, scP = (M_X1 / F['m'] / 1e6, M_X1 / H['m'] / 1e6, M_X1 / (F['m'] + H['m']) / 1e6)
    for s in SS:
        of = sum(F['w'][f'{s}|{wv}'][0] for wv in range(2, 17)) * scF
        oh = sum(H['w'][f'{s}|{wv}'][0] for wv in range(2, 17)) * scH
        n_acc, sh, sk, sc = [F['stats'][str(s)][j] + H['stats'][str(s)][j] for j in range(4)]
        print(f's={s}: hop-charged oracle (continuations at 5.7 ns/hop, perfect choice) fit {of:.2f}, held {oh:.2f} '
              f'ms x233; accepted {n_acc}, mean hops {sh / max(n_acc, 1):.2f} vs mean kret {sk / max(n_acc, 1):.1f}, '
              f'continuation cost {sc * scP:.2f} ms x233 (inside the oracle)')
    print('s\tlookup\tDP read\twidths (fit)\tUB fit\tUB held\tUB pooled (bar 8.05)')
    for s in SS:
        for look, rd, lab in ((2.85, 2.85, 'P9.3 realised x2'), (2.85, 2.27, 'realised lookup + L2 dependent hop'),
                              (1.15, 2.27, 'MLP hop + L2 dependent hop (UNREALISED lookup)')):
            W = [wv for wv in range(2, 17) if F['w'][f'{s}|{wv}'][0] > MERGE * F['w'][f'{s}|{wv}'][1] +
                 look * F['w'][f'{s}|{wv}'][2] + rd * F['w'][f'{s}|{wv}'][3]]
            uf, uh = ub(F, s, W, look, rd), ub(H, s, W, look, rd)
            print(f'{s}\t{look}\t{rd}\t{W[0] if W else "-"}..{W[-1] if W else "-"}\t{uf * scF:.2f}\t{uh * scH:.2f}\t'
                  f'{(uf + uh) * scP:.2f}\t({lab}; continuation hops at 5.7 inside the oracle)')


if __name__ == '__main__':
    if sys.argv[1] == 'dump':
        dump(sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
    else:
        combine(sys.argv[2], sys.argv[3])
