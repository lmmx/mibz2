"""R6 mtf-window, step 4 (ANALYSIS ONLY): C-thin selection (R1 lyndon C-thin; R4 lyndon-thin-predictor oracle)
against MTF-record windows.

Oracle labels: R4's exact greedy4 replay (rounds/R4/lyndon-thin-predictor/core.py, imported read-only) at the arms
(lf 2.85 ns, s = 0) [P9.3 realised] and (lf 1.43 ns, s = 0) [unrealised chase price]. For every thin group G_0
(2 <= w <= 16) the chain G_t = LF^t(G_0) runs while G_{t-1} lies inside one run (l steps); we record the largest run
distance |run(G_t) - run(G_0)| over t <= l (the content the selection depends on), then test MTF-window keys
((byte, min(w,17), min(rank,64)) for runs k-W..k+W) as in mw_window.py: Bayes error, fit -> held-out majority table,
and the best single MTF feature's precision/recall.

usage: python3 mw_cthin.py DIR fit_ids... -- held_ids...
"""
import sys

import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import walk, materialise, greedy, B  # noqa: E402

VV, KC = 3.38, 9.4
WS = [0, 1, 2, 4, 8, 16, 32, 64, 128, 256, 1024, 4096, 16384]

a = sys.argv[1:]
d = a[0]
sep = a.index('--')
fit = [int(x) for x in a[1:sep]]
held = [int(x) for x in a[sep + 1:]]
ids = fit + held
rows = []
for i in ids:
    b = B.load(i)
    g = walk(b)
    w, rem, ell, pin = g['w'], g['rem'], g['ell'], g['pin']
    fr = (w - 1) / w
    cand = np.flatnonzero((VV * rem * fr > 23.4 + KC * (w - 1)) & (ell >= 2))
    GG, RR, TT = materialise(b, g, cand)
    lab = {}
    for pc in (2.85, 1.43):
        acc, _, _ = greedy(b.n, cand, rem, fr, w, pc * ell.astype(float), GG, RR, VV, KC, 23.4, excl=pin)
        y = np.zeros(len(w), bool)
        y[acc] = True
        lab[pc] = y
    # chain dependency distance (max |run(G_t) - run(G_0)| over the walked steps)
    st, ln, by = b.runs()
    nr = len(st)
    run_of = np.repeat(np.arange(nr, dtype=np.int64), ln)
    lf = b.lf()
    idx = g['idx']
    lo = st[idx].astype(np.int64)
    r0 = idx.astype(np.int64)
    dmax = np.zeros(len(idx), np.int64)
    act = np.arange(len(idx))
    while len(act):
        rr = run_of[lo[act]]
        inside = run_of[lo[act] + w[act] - 1] == rr
        act = act[inside]
        if not len(act):
            break
        lo[act] = lf[lo[act]]
        dmax[act] = np.maximum(dmax[act], np.abs(run_of[lo[act]] - r0[act]))
    z = np.load(f'{d}/runs_{i:03d}.npz')
    rows.append(dict(id=i, idx=idx, w=w, ell=ell, dmax=dmax, y285=lab[2.85], y143=lab[1.43], by=z['by'].astype(np.int64),
                     ln=z['ln'].astype(np.int64), rk=z['rk'].astype(np.int64), m=g['m']))
    print(f'block {i}: thin groups {len(idx)}, selected lf2.85 {int(lab[2.85].sum())}, lf1.43 {int(lab[1.43].sum())}',
          flush=True)

Y = {k: np.concatenate([r[k] for r in rows]) for k in ('y285', 'y143', 'ell', 'dmax', 'w')}
N = len(Y['w'])
print(f'\nthin groups {N}; selected lf2.85 {int(Y["y285"].sum())} ({Y["y285"].mean():.4%}); '
      f'lf1.43 {int(Y["y143"].sum())} ({Y["y143"].mean():.4%})')
for name, sel in (('all groups', np.ones(N, bool)), ('selected lf2.85', Y['y285']), ('selected lf1.43', Y['y143'])):
    dm = Y['dmax'][sel]
    print(f'{name:18s} chain l mean {Y["ell"][sel].mean():.2f}; max run distance along the chain <= W: ' +
          ' '.join(f'{w}:{np.mean(dm <= w):.4%}' for w in WS))
# MTF window keys over the groups
isfit = np.concatenate([np.full(len(r['idx']), r['id'] in fit) for r in rows])
print('\nW\tlabel\tN\tbase\tbayes_err\tunique_key\theld_cov\theld_TP\theld_FP\theld_FN\theld_precision\theld_recall')
for W in (0, 1, 2):
    feats = []
    for r in rows:
        nr = len(r['by'])
        cols = []
        for j in range(-W, W + 1):
            q = r['idx'] + j
            ok = (q >= 0) & (q < nr)
            qq = np.clip(q, 0, nr - 1)
            cols += [np.where(ok, r['by'][qq], -1), np.where(ok, np.minimum(r['ln'][qq], 17), -1),
                     np.where(ok, np.minimum(r['rk'][qq], 64), -1)]
        feats.append(np.stack(cols, 1))
    X = np.concatenate(feats)
    _, inv = np.unique(X, axis=0, return_inverse=True)
    inv = inv.ravel()
    K = inv.max() + 1
    ca = np.bincount(inv, minlength=K)
    for lk in ('y285', 'y143'):
        y = Y[lk].astype(np.int64)
        n1 = np.bincount(inv, weights=y, minlength=K)
        bayes = 1 - np.maximum(ca - n1, n1).sum() / N
        f1 = np.bincount(inv[isfit], weights=y[isfit], minlength=K)
        fN = np.bincount(inv[isfit], minlength=K)
        hk, hy = inv[~isfit], y[~isfit]
        cov = fN[hk] > 0
        pred = cov & (f1[hk] * 2 > fN[hk])
        tp, fp, fn = int((pred & (hy == 1)).sum()), int((pred & (hy == 0)).sum()), int((~pred & (hy == 1)).sum())
        prec = tp / max(1, tp + fp)
        rec = tp / max(1, tp + fn)
        print(f'{W}\t{lk}\t{N}\t{y.mean():.4f}\t{bayes:.4f}\t{(ca[inv] == 1).mean():.4f}\t{cov.mean():.4f}\t{tp}\t{fp}\t'
              f'{fn}\t{prec:.4f}\t{rec:.4f}')
# best single MTF feature thresholds (own rank, neighbour ranks), precision/recall on held
print('\nsingle MTF features on held-out (lf2.85 labels): feature, rule, selected, precision, recall')
hy = Y['y285'][~isfit]
feat = {}
for r in rows:
    nr = len(r['by'])
    i0 = r['idx']
    rk = r['rk']
    feat.setdefault('rank', []).append(rk[i0])
    feat.setdefault('rank_prev', []).append(np.where(i0 > 0, rk[np.maximum(i0 - 1, 0)], -1))
    feat.setdefault('rank_next', []).append(np.where(i0 + 1 < nr, rk[np.minimum(i0 + 1, nr - 1)], -1))
    feat.setdefault('w', []).append(r['w'])
feat = {k: np.concatenate(v)[~isfit] for k, v in feat.items()}
for k, v in feat.items():
    best = None
    for thr in (1, 2, 3, 4, 6, 8, 12, 16):
        for rule in ('<=', '>='):
            s = (v <= thr) if rule == '<=' else (v >= thr)
            s &= v >= 0
            if s.sum() == 0:
                continue
            prec = hy[s].mean()
            rec = hy[s].sum() / max(1, hy.sum())
            if best is None or prec > best[3]:
                best = (k, f'{rule}{thr}', int(s.sum()), prec, rec)
    print(f'{best[0]}\t{best[1]}\t{best[2]}\t{best[3]:.4f}\t{best[4]:.4f}')
