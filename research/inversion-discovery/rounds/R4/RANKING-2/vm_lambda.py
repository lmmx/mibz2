"""RANKING-2 (R4 skeptical ranker): REJECT-ONLY VM evidence on the per-visit spelling price (lambda).

Question: the stale model split puts 0.493 of spell_settle (29.79 ms x1 pf) on visits; the catalogue copy row
word_copy_le16 (0.52 ns 10T, i9p:4975) explains only 13.8 ms of it.  Does Open's measured spelling stage scale
per visit (lambda ~ 1.12) or not (lambda ~ 0.5)?  Data: per-block VM stage medians (cost-map
results/stage-times-vm.tsv) against per-block Open counts (results/block-costs.tsv), 233 Open blocks, fit on the
campaign's fit split, validated on held-out.  VM timings may only reject: the output is a SHARE of the VM stage
explained by visits, used only to say whether the VM contradicts the stale share.
usage: python3 -B vm_lambda.py
"""
import sys
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B  # noqa: E402

R = '/home/user/mibz2/research/cost-map/results/'


def tsv(path):
    rows = [l.rstrip('\n').split('\t') for l in open(path)]
    h = rows[0]
    return {r[0]: dict(zip(h, r)) for r in rows[1:]}


C = tsv(R + 'block-costs.tsv')
T = tsv(R + 'stage-times-vm.tsv')
ids = [k for k in C if C[k]['is_open'] == '1' and k in T]
fit, held = B.split()
fit = {str(i) for i in fit}
held = {str(i) for i in held}
print(f"open blocks {len(ids)}; fit {sum(i in fit for i in ids)}; held {sum(i in held for i in ids)}")

f = lambda k, c: float(C[k][c])
t = lambda k, c: float(T[k][c])
X = {
    'm': np.array([f(k, 'm') for k in ids]),
    'long': np.array([f(k, 'long_spells') for k in ids]),
    'n': np.array([f(k, 'n') for k in ids]),
    'pages': np.array([f(k, 'num_pages') for k in ids]),
}
isfit = np.array([k in fit for k in ids])
cv = lambda v: v.std() / v.mean()
print("CV across open blocks: n %.3f  m %.3f  long %.3f  corr(m,long) %.3f" % (cv(X['n']), cv(X['m']), cv(X['long']),
      np.corrcoef(X['m'], X['long'])[0, 1]))
I9 = {'spelling': 0.76 * 60.43, 'chase_or_walk': 38.07}   # x1 ms pf: spell_settle minus settle share 0.24 (prices.md s3); chase stage
for stage in ('spelling_med_us', 'spelling_min_us', 'chase_or_walk_med_us', 'chase_or_walk_min_us'):
    y = np.array([t(k, stage) for k in ids]) * 1e3          # ns
    base = stage.rsplit('_', 2)[0]
    for cols, const in ((('m', 'long'), True), (('m', 'long', 'n'), False), (('m', 'long', 'n'), True)):
        A = np.column_stack([X[c] for c in cols] + ([np.ones(len(ids))] if const else []))
        coef, *_ = np.linalg.lstsq(A[isfit], y[isfit], rcond=None)
        pred = A @ coef
        rel = lambda msk: np.sqrt(np.mean(((pred[msk] - y[msk]) / y[msk]) ** 2))
        tot = y.sum()
        share = {c: coef[i] * X[c].sum() / tot for i, c in enumerate(cols)}
        if const:
            share['const'] = coef[-1] * len(ids) / tot
        rng = np.random.default_rng(7)
        fidx = np.flatnonzero(isfit)
        bs = []
        for _ in range(400):
            s = rng.choice(fidx, size=len(fidx), replace=True)
            cb, *_ = np.linalg.lstsq(A[s], y[s], rcond=None)
            bs.append(cb[0] * X['m'].sum() / tot)
        lo, hi = np.percentile(bs, [5, 95])
        lam = share['m'] * I9[base] / 26.567581
        print(f"{stage:22s} ~ {'+'.join(cols) + ('+1' if const else ''):12s} | VM sum {tot / 1e6:7.2f} ms | per-visit "
              f"{coef[0]:6.3f} ns VM | shares " + " ".join(f"{c} {v:+.3f}" for c, v in share.items())
              + f" | m-share 90% CI [{lo:.3f}, {hi:.3f}] -> i9-share-transfer per visit {lam:.3f} ns "
              f"[{lo * I9[base] / 26.567581:.3f}, {hi * I9[base] / 26.567581:.3f}] | rel-rms fit {rel(isfit):.3f} held {rel(~isfit):.3f}")
print("stale split of spell_settle: per-visit 0.493, long 0.267, settle/bytes 0.240 -> of spelling alone: per-visit "
      f"{0.493 / 0.76:.3f}, long {0.267 / 0.76:.3f}")
print("catalogue: lambda 0.52 -> per-visit 13.82 ms; stale 1.121 -> 29.79 ms; i9 spelling (excl. settle) "
      f"{I9['spelling']:.2f} ms; long visits 1,707,792 x 9.43 (release-prices:43 H) = {1.707792 * 9.43:.2f} ms")
