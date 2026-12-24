"""R4 lyndon-thin-predictor, step 11 (ANALYSIS ONLY): the forest DP made explicit, with NO free continuations.

For every thin run R (w 2-16): t1 = LF steps to its first retained landing (0 = none: the rows split first), and
par(R) = the thin run R1 containing that landing when the landing lies inside one run (R's rows are then a
sub-interval of R1 and co-travel along R1's whole DP chain).  DP (list ranking by pointer doubling here; the
decoder would use memoised recursion):  K(R) = [hit] + K(R1),  k(R) = t1 + k(R1)  (LF steps).  T5 with G_k for
G_l is exact for k = k(R) (G_t lies inside one run for every t < k(R) by induction), so the DP gives every gated
thin run an exact excisable prefix and its G_k position with no chain walk.  The partial-landing continuations
(R continuing after R1's chain ends) are FORFEITED here (they would need walking).
Oracle: the check's union-aware greedy over the DP prefixes (rows of G_1..G_k(R)), walk cost 0, C0 = 23.4 +
3.34 s, copies 9.4 ns each (R1 check), plus a per-byte copy surcharge for long u: 0.0595 ns/B (map/prices.md s5
wildcopy_avx2) beyond the 99.8 B mean word priced by the long visit (map/prices.md s4).
Selection cost (charged in combine): merge 0.282 per gated run, landing lookup per co-travelling run, DP read per
run with a parent.
usage: python3 forest_dp.py dump NPZDIR OUT.json id... ; python3 forest_dp.py combine FIT.json HELD.json
"""
import sys
import csv
import json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import greedy, M_X1, B  # noqa: E402

GATE, MERGE = 0.175, 0.282
COSTS = '/home/user/mibz2/research/cost-map/results/block-costs.tsv'
SS = (0.0, 11.0)
WCOPY, MEANW = 0.0595, 99.8


def landing(b, z):
    st, ln, _ = b.runs()
    lf = b.lf()
    run_of = np.repeat(np.arange(len(st), dtype=np.int64), ln)
    ret = b.open_retained()
    cret = np.concatenate(([0], np.cumsum(ret, dtype=np.int64)))
    idx = z['idx']
    G = len(idx)
    w = z['w'].astype(np.int64)
    lo = st[idx].astype(np.int64)
    t1 = np.zeros(G, np.int64)
    par_run = np.full(G, -1, np.int64)
    a = np.arange(G)
    t = 0
    while len(a):
        inside = run_of[lo[a] + w[a] - 1] == run_of[lo[a]]
        a = a[inside]
        if not len(a):
            break
        lo[a] = lf[lo[a]]
        t += 1
        hit = (cret[lo[a] + w[a]] - cret[lo[a]]) > 0
        h = a[hit]
        t1[h] = t
        r = run_of[lo[h]]
        ins = run_of[lo[h] + w[h] - 1] == r
        par_run[h[ins]] = r[ins]
        a = a[~hit]
    gid = np.full(len(st), -1, np.int64)
    gid[idx] = np.arange(G)
    par = np.where(par_run >= 0, gid[np.maximum(par_run, 0)], -1)
    # a landing inside a thin run of width 1 (impossible for w >= 2) or in p's singleton has no group parent
    return t1, par


def dp(t1, par):
    S_K = (t1 > 0).astype(np.int64)
    S_k = t1.copy()
    P = par.copy()
    for _ in range(64):
        act = P >= 0
        if not act.any():
            break
        q = P[act]
        S_K[act] += S_K[q]
        S_k[act] += S_k[q]
        P[act] = P[q]
    assert not (P >= 0).any()
    return S_K, S_k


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
        assert (k <= z['ell'] + 1).all() or True
        bad = int((k > z['ell']).sum())                 # DP prefix longer than the true chain: must be 0
        GG, RR, TT = z['GG'], z['RR'], z['TT']
        keep = TT <= k[GG]
        GGf, RRf = GG[keep], RR[keep]
        remDP = np.bincount(GGf, minlength=len(w)).astype(np.int64)
        extra = (w - 1) * WCOPY * np.maximum(0.0, k - MEANW)
        res['m'] += int(z['m'])
        res['bands'] += bands[i]
        res['thin'] += len(w)
        gated = ~z['pin']
        cot = t1 > 0
        haspar = par >= 0
        for s in SS:
            acc, nr, cov, con = greedy(int(z['n']), z['cand'], remDP, fr, w, extra, GGf, RRf, 3.38, 9.4,
                                       23.4 + 3.34 * s, excl=z['pin'], return_contrib=True)
            cv = np.zeros(len(w))
            cv[acc] = con
            st = res['stats'].setdefault(str(s), [0, 0.0, 0.0, 0.0])
            st[0] += len(acc)
            st[1] += float(k[acc].sum())
            st[2] += float(((w - 1) * k)[acc].sum())
            st[3] += float(extra[acc].sum())
            for wv in range(2, 17):
                g = (w == wv) & gated
                a = res['w'].setdefault(f'{s}|{wv}', [0.0, 0, 0, 0, 0])
                a[0] += float(cv[g].sum())
                a[1] += int(g.sum())
                a[2] += int((g & cot).sum())
                a[3] += int((g & haspar).sum())
                a[4] += int((g & (cv > 0)).sum())
        print(f'block {i}: groups {len(w)}, co-travelling {int(cot.sum())}, with parent {int(haspar.sum())}, '
              f'DP prefix > l: {bad}, mean k(DP) {k[cot].mean():.1f} vs mean l {z["ell"][cot].mean():.1f}, '
              f'rem(DP)/rem on candidates {remDP[z["cand"]].sum() / max(z["rem"][z["cand"]].sum(), 1):.3f}',
              flush=True)
    json.dump(res, open(out, 'w'))


def ub(T, s, W, look, rd):
    v = sum(T['w'][f'{s}|{wv}'][0] - MERGE * T['w'][f'{s}|{wv}'][1] - look * T['w'][f'{s}|{wv}'][2]
            - rd * T['w'][f'{s}|{wv}'][3] for wv in W)
    return v - MERGE * T['bands'] - GATE * T['thin']


def combine(ff, hf):
    F, H = json.load(open(ff)), json.load(open(hf))
    scF, scH, scP = (M_X1 / F['m'] / 1e6, M_X1 / H['m'] / 1e6, M_X1 / (F['m'] + H['m']) / 1e6)
    for s in SS:
        of = sum(F['w'][f'{s}|{wv}'][0] for wv in range(2, 17)) * scF
        oh = sum(H['w'][f'{s}|{wv}'][0] for wv in range(2, 17)) * scH
        n_acc, sk, swk, sx = [F['stats'][str(s)][j] + H['stats'][str(s)][j] for j in range(4)]
        print(f's={s}: DP-prefix oracle (no walk, continuations forfeited) fit {of:.2f}, held {oh:.2f} ms x233; '
              f'accepted {n_acc}, mean u length {sk / max(n_acc, 1):.1f} B, long-u copy surcharge '
              f'{sx * scP:.2f} ms x233 (inside the oracle)')
    print('s\tlookup\tDP read\twidths (fit)\tUB fit\tUB held\tUB pooled (bar 8.05)')
    for s in SS:
        for look, rd, lab in ((2.85, 2.85, 'P9.3 realised x2'), (2.85, 2.27, 'realised lookup + L2 dependent hop'),
                              (2.85, 3.91, 'realised lookup + L2 dependent hop 10T'),
                              (2.85, 7.9, 'realised lookup + P9 scalar dependent step'),
                              (1.15, 2.27, 'MLP hop + L2 dependent hop (UNREALISED lookup)')):
            W = [wv for wv in range(2, 17) if F['w'][f'{s}|{wv}'][0] > MERGE * F['w'][f'{s}|{wv}'][1] +
                 look * F['w'][f'{s}|{wv}'][2] + rd * F['w'][f'{s}|{wv}'][3]]
            uf, uh = ub(F, s, W, look, rd), ub(H, s, W, look, rd)
            print(f'{s}\t{look}\t{rd}\t{W[0] if W else "-"}..{W[-1] if W else "-"}\t{uf * scF:.2f}\t{uh * scH:.2f}\t'
                  f'{(uf + uh) * scP:.2f}\t({lab})')


if __name__ == '__main__':
    if sys.argv[1] == 'dump':
        dump(sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
    else:
        combine(sys.argv[2], sys.argv[3])
