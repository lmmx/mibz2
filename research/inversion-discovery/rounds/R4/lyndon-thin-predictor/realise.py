"""R4 lyndon-thin-predictor, step 6 (ANALYSIS ONLY): REALISED run-only policies with exact union-aware credit.

Policy: free gate (w >= WLO, primary-chain groups excluded) -> exact chain walk from G_0 with a sequential test
(at LF checkpoints k >= KS, k < l: continue iff kret(k) >= ceil(A*k - Bt); stop at CAP) -> the walked prefix
(T5 with G_k for G_l, exact) is a candidate if it pays on its own -> candidates are accepted by the check's greedy in
decreasing standalone value with union-aware credit (most favourable acceptance; storing the walked rows is an
uncharged CONDITIONAL allowance) -> net = VV*sum new*fr - C0*|A| - KC*sum(w-1) - walk(all gated) - gate.
Walk prices: 'lf' PC per LF step; 'bs' band space, 2.85 ns per lookup, 2 lookups per retained landing + 1 split check.
usage: python3 realise.py search ARM NPZDIR OUT.json fit_ids...     (ARM: lf1.43 | lf2.85 | lf7.9 | bs)
       python3 realise.py eval ARM NPZDIR POL.json held_ids...
"""
import sys
import json
import itertools
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import KCHK, M_X1  # noqa: E402
from bound import prep  # noqa: E402

VV, KC, C0 = 3.38, 9.4, 23.4
GATE_NS = 0.175
LOOKUP = 2.85
MERGE = 0.282
INF = 10 ** 9
ARMPC = {'lf1.43': 1.43, 'lf2.85': 2.85, 'lf7.9': 7.9, 'bs': None}
ORACLE_KEY = {'lf1.43': 'lf1.43', 'lf2.85': 'lf2.85', 'lf7.9': 'lf7.9', 'bs': 'bs5.7'}


def load(d, i):
    z = prep(d, i)
    # prefix rem at every checkpoint for candidates
    G = len(z['w'])
    cand = z['cand']
    GG, TT = z['GG'], z['TT']
    lo = np.searchsorted(GG, cand, 'left')
    hi = np.searchsorted(GG, cand, 'right')
    remat = np.zeros((len(KCHK), G), np.int64)
    for j, k in enumerate(KCHK):
        c = np.zeros(len(GG) + 1, np.int64)
        c[1:] = np.cumsum(TT <= k)
        remat[j, cand] = c[hi] - c[lo]
    z['remat'] = remat
    z['plo'] = np.zeros(G, np.int64)
    z['plo'][cand] = lo
    return z


def stops(z, KS, A, Bt, CAP):
    w, ell, kat = z['w'], z['ell'], z['kat']
    th = np.ceil(A * KCHK - Bt)
    testk = (KCHK >= KS)[:, None] & (KCHK[:, None] < ell[None, :])
    ev = (testk & (kat < th[:, None])) | ((KCHK[:, None] >= CAP) & (KCHK[:, None] < ell[None, :]))
    any_ev = ev.any(0)
    j = np.where(any_ev, ev.argmax(0), 0)
    ar = np.arange(len(w))
    sstar = np.where(any_ev, KCHK[j], ell)
    kst = np.where(any_ev, kat[j, ar], z['kret'])
    rst = np.where(any_ev, z['remat'][j, ar], z['rem'])
    return sstar, kst, rst, any_ev


def run(z, pol, arm, st):
    WLO, KS, A, Bt, CAP = pol
    sstar, kst, rst, abandoned = st
    w = z['w']
    fr = (w - 1) / w
    gated = (w >= WLO) & ~z['pin']
    if arm == 'bs':
        # first band step: I-order merge against sealed bands (0.282 ns, map/prices.md s5 cmp32_avx2) + D->run
        # lookup; later band steps 2 lookups; a natural end costs one more lookup (split seen); kret = 0: merge only
        walk = np.where(kst >= 1, MERGE + LOOKUP * (2 * kst - 1 + np.where(abandoned, 0, 1)), MERGE)
    else:
        walk = ARMPC[arm] * sstar
    walk_ns = float(walk[gated].sum())
    thr = C0 + KC * (w - 1)
    cand = np.flatnonzero(gated & (VV * rst * fr > thr))
    key = VV * rst[cand] * fr[cand] - thr[cand]
    order = cand[np.argsort(-key, kind='stable')]
    cov = np.zeros(int(z['n']), bool)
    RR, plo = z['RR'], z['plo']
    credit_rows = 0.0
    acc = []
    for g in order.tolist():
        rr = RR[plo[g]:plo[g] + rst[g]]
        new = rr[~cov[rr]]
        if VV * len(new) * fr[g] > thr[g]:
            cov[new] = True
            credit_rows += len(new) * fr[g]
            acc.append(g)
    acc = np.array(acc, np.int64)
    ex = C0 * len(acc) + KC * float((w[acc] - 1).sum())
    net = VV * credit_rows - ex - walk_ns - GATE_NS * len(w)
    return dict(net=net, credit=VV * credit_rows, ex=ex, walk=walk_ns, gate=GATE_NS * len(w), acc=acc,
                gated=gated, nwalk=float((sstar if arm != 'bs' else 2 * kst + 1)[gated].sum()))


GRID = list(itertools.product((3, 4, 6, 9, 12), (1, 2, 4, 8), (0.0, 0.2, 0.35, 0.5, 0.65, 0.8, 1.0), (0.0, 1.0, 2.0),
                            (64, 256, INF)))


def search(arm, d, out, ids):
    Z = [load(d, i) for i in ids]
    mm = sum(int(z['m']) for z in Z)
    sc = M_X1 / mm / 1e6
    res = []
    cache = {}
    for pol in GRID:
        tk = pol[1:]
        tot = 0.0
        for bi, z in enumerate(Z):
            if (bi, tk) not in cache:
                cache[(bi, tk)] = stops(z, *tk)
            tot += run(z, pol, arm, cache[(bi, tk)])['net']
        res.append((tot * sc, pol))
    res.sort(key=lambda x: -x[0])
    oracle = sum(float(z['contrib'][ORACLE_KEY[arm]].sum()) for z in Z) * sc
    print(f'arm {arm} fit {ids} (m {mm}, scale {M_X1 / mm:.2f}): oracle {oracle:.2f} ms x233; best policies '
          f'(WLO, KS, A, B, CAP) by realised fit net:')
    for v, p in res[:8]:
        print(f'  {v:8.2f} ms x233  {p}')
    print(f'  worst {res[-1][0]:.2f}; policies evaluated {len(res)}')
    json.dump([list(p) for _, p in res[:5]], open(out, 'w'))


def evaluate(arm, d, polfile, ids):
    pols = [tuple(p) for p in json.load(open(polfile))]
    Z = [load(d, i) for i in ids]
    mm = sum(int(z['m']) for z in Z)
    sc = M_X1 / mm / 1e6
    oracle = sum(float(z['contrib'][ORACLE_KEY[arm]].sum()) for z in Z) * sc
    print(f'arm {arm} held-out {ids} (m {mm}, scale {M_X1 / mm:.2f}): oracle {oracle:.2f} ms x233 (bar 8.05)')
    for pol in pols:
        R = [run(z, pol, arm, stops(z, *pol[1:])) for z in Z]
        part = {k: sum(r[k] for r in R) * sc for k in ('net', 'credit', 'ex', 'walk', 'gate')}
        tp = sel = pos = wtp = wsel = 0
        vtp = vpos = 0.0
        for z, r in zip(Z, R):
            cv = z['contrib'][ORACLE_KEY[arm]]
            o = cv > 0
            a = np.zeros(len(o), bool)
            a[r['acc']] = True
            tp += int((a & o).sum()); sel += int(a.sum()); pos += int(o.sum())
            wtp += int((r['gated'] & o).sum()); wsel += int(r['gated'].sum())
            vtp += float(cv[a & o].sum()); vpos += float(cv[o].sum())
        print(f'  {pol}: realised net {part["net"]:.2f} = credit {part["credit"]:.2f} - excision {part["ex"]:.2f} - '
              f'walk {part["walk"]:.2f} - gate {part["gate"]:.2f} ms x233 | walked {wsel} (precision '
              f'{100 * wtp / max(wsel, 1):.2f}%, recall {100 * wtp / max(pos, 1):.1f}%), walk units '
              f'{sum(r["nwalk"] for r in R):.0f} | accepted {sel} (precision {100 * tp / max(sel, 1):.1f}%, recall '
              f'{100 * tp / max(pos, 1):.1f}%, oracle-value recall {100 * vtp / max(vpos, 1e-9):.1f}%) of oracle {pos}',
              flush=True)


if __name__ == '__main__':
    mode, arm, d, f = sys.argv[1:5]
    ids = [int(x) for x in sys.argv[5:]]
    (search if mode == 'search' else evaluate)(arm, d, f, ids)
