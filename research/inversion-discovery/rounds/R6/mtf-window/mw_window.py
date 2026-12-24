"""R6 mtf-window, step 2 (ANALYSIS ONLY): can ANY function of an MTF-record window decide a per-run downstream
decision? For window radius W the key of run k is ((byte, min(width,17), min(MTF rank,64)) for runs k-W..k+W),
optionally with per-byte state S_k = (width class, run distance (cap 64), MTF rank (cap 64)) of the previous run of
the same byte (O(1) words per byte). For each decision we report on the pooled sample:
  - Bayes error: the least misclassification rate of ANY function of the key on this sample (a lower bound on the
    error of every window rule: two runs with one key and different labels cannot both be right);
  - unique-key share (keys seen once decide nothing beyond memorisation);
  - fit -> held-out: majority table learned on fit blocks, applied to held-out blocks: coverage, accuracy on
    covered runs, and the "pure-key" rule (keys unanimous on fit): runs it would decide and its held-out errors
    (an exact rule must make 0 errors).
Decisions over thin runs (w <= 16): LITU all rows literal; HEAD run head starts a maximal band; ANY run holds a
maximal-band start. Inputs: runs_*.npz from mw_counts.py.

usage: python3 mw_window.py DIR fit_ids... -- held_ids...
"""
import sys

import numpy as np

a = sys.argv[1:]
d = a[0]
sep = a.index('--')
fit = [int(x) for x in a[1:sep]]
held = [int(x) for x in a[sep + 1:]]
ids = fit + held
blk = []
for i in ids:
    z = np.load(f'{d}/runs_{i:03d}.npz')
    blk.append({k: z[k] for k in z.files})


def prev_same(by):
    """per-byte state: index of the previous run of the same byte (-1 if none)"""
    last = -np.ones(256, np.int64)
    out = np.empty(len(by), np.int64)
    for k, c in enumerate(by.tolist()):
        out[k] = last[c]
        last[c] = k
    return out


for z in blk:
    z['prev'] = prev_same(z['by'])


def keys(W, state):
    feats, labs, isfit = [], {k: [] for k in ('litu', 'head_start', 'any_start')}, []
    for bi, z in enumerate(blk):
        by, ln, rk = z['by'].astype(np.int64), np.minimum(z['ln'], 17).astype(np.int64), np.minimum(z['rk'], 64)
        nr = len(by)
        sel = np.flatnonzero(z['thinrun'])
        cols = []
        for j in range(-W, W + 1):
            q = sel + j
            ok = (q >= 0) & (q < nr)
            qq = np.clip(q, 0, nr - 1)
            cols += [np.where(ok, by[qq], -1), np.where(ok, ln[qq], -1), np.where(ok, rk[qq], -1)]
        if state:
            pv = z['prev'][sel]
            okp = pv >= 0
            pq = np.maximum(pv, 0)
            cols += [np.where(okp, ln[pq], -1), np.where(okp, np.minimum(sel - pv, 64), -1),
                     np.where(okp, rk[pq], -1)]
        feats.append(np.stack(cols, 1))
        for k in labs:
            labs[k].append(z[k][sel].astype(np.int64))
        isfit.append(np.full(len(sel), ids[bi] in fit))
    X = np.concatenate(feats)
    _, inv = np.unique(X, axis=0, return_inverse=True)
    return inv.ravel(), {k: np.concatenate(v) for k, v in labs.items()}, np.concatenate(isfit)


print(f'fit {fit} held {held}')
print('W\tstate\tdecision\tN\tbase_rate\tbayes_err_all\tunique_key_share\theld_coverage\theld_acc_covered\t'
      'held_majority_err_overall(uncovered=majority)\tpure_rule_decides\tpure_rule_held_errors')
for W in (0, 1, 2, 3):
    for state in (False, True):
        inv, labs, isfit = keys(W, state)
        K = inv.max() + 1
        cnt_all = np.bincount(inv, minlength=K)
        uniq = float((cnt_all[inv] == 1).mean())
        for name, y in labs.items():
            n1 = np.bincount(inv, weights=y, minlength=K)
            n0 = cnt_all - n1
            bayes = 1 - np.maximum(n0, n1).sum() / len(y)
            base = y.mean()
            f1 = np.bincount(inv[isfit], weights=y[isfit], minlength=K)
            fN = np.bincount(inv[isfit], minlength=K)
            hk = inv[~isfit]
            hy = y[~isfit]
            cov = fN[hk] > 0
            pred = (f1[hk] * 2 >= fN[hk]).astype(np.int64)
            maj = int(y[isfit].mean() >= 0.5)
            acc_cov = float((pred[cov] == hy[cov]).mean()) if cov.any() else float('nan')
            pred_all = np.where(cov, pred, maj)
            err_all = float((pred_all != hy).mean())
            pure = cov & ((f1[hk] == 0) | (f1[hk] == fN[hk]))
            pure_err = int((pred[pure] != hy[pure]).sum())
            print(f'{W}\t{int(state)}\t{name}\t{len(y)}\t{base:.4f}\t{bayes:.4f}\t{uniq:.4f}\t{cov.mean():.4f}\t'
                  f'{acc_cov:.4f}\t{err_all:.4f}\t{pure.mean():.4f}\t{pure_err}')
