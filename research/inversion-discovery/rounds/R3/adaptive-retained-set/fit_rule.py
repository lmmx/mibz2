"""Best-effort LOCAL rule: linear score on run-local features fitted (numpy lstsq) on FIT blocks to predict the
exact greedy-oracle removal set; rule = score > theta. theta chosen on fit blocks by EXACT joint P8 net; then the
rule is evaluated EXACTLY (full recomputation) on HELD-OUT blocks. Features are pass-1-local (L-order) or
F-image-local (one run-space merge: LF(U) start = C[c] + occ_c(s); the L-runs covering LF(U)'s ends).
Usage: python3 fit_rule.py STEP P1 FITIDS HELDIDS   (ids comma-separated)"""
import sys, json
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R3/adaptive-retained-set')
import arsim as S
from greedy_feats import run_feats


def design(c, f):
    w = f['w'].astype(float)
    thin = c.ln <= 16
    wl = np.concatenate(([999], c.ln[:-1])).astype(float)
    wr = np.concatenate((c.ln[1:], [999])).astype(float)
    lf = c.b.lf()
    f0 = lf[c.st]
    f1 = f0 + c.ln - 1
    wimg0 = c.ln[c.runid[f0]].astype(float)
    wimg1 = c.ln[c.runid[f1]].astype(float)
    cols = [np.ones_like(w)]
    names = ['1']
    for k in range(2, 17):
        cols.append((w == k).astype(float)); names.append(f'w={k}')
    for nm in ('iso', 'edge', 'pc_thick', 'nc_thick', 'aid', 'faid', 'img_thick_lo', 'img_thick_hi', 'img_one_run'):
        cols.append(f[nm].astype(float)); names.append(nm)
    for nm, v in (('wl>16', wl > 16), ('wr>16', wr > 16), ('wl<w', wl < w), ('wr<w', wr < w),
                  ('wimg0>16', wimg0 > 16), ('wimg1>16', wimg1 > 16), ('wimg0=w', wimg0 == w),
                  ('comp<=16', f['comp_rows'] <= 16), ('comp<=32', f['comp_rows'] <= 32), ('comp<=64', f['comp_rows'] <= 64),
                  ('cruns<=2', f['comp_runs'] <= 2), ('cruns<=4', f['comp_runs'] <= 4)):
        cols.append(v.astype(float)); names.append(nm)
    # interactions with width >= 9
    w9 = (w >= 9).astype(float)
    for nm in ('iso', 'edge', 'pc_thick', 'nc_thick', 'aid', 'img_thick_lo', 'img_thick_hi', 'img_one_run'):
        cols.append(w9 * f[nm]); names.append('w9*' + nm)
    X = np.stack(cols, 1)
    return X, names


def exact(c, rm, step, p1):
    base = S.analyse(c, c.open_mask())
    keep = (c.ln <= 16) & ~rm
    a = S.analyse(c, c.mask_from_runs(keep))
    d = {'d_m': a['m'] - base['m'], 'd_long': a['long_visits'] - base['long_visits'], 'd_bands': a['bands'] - base['bands'],
         'd_steps': a['steps'] - base['steps'], 'd_frags': a['frags'] - base['frags']}
    for nm in ('lit', 'short', 'long'):
        d['d_vis_' + nm] = a['visits_' + nm] - base['visits_' + nm]
    return float(S.price(d, step, p1)), d, base['m']


def main(step, p1, fit, held):
    tag = f'{step}_{p1}'
    Xs, ys, ctx = [], [], {}
    for i in fit + held:
        c = S.Ctx(i)
        f = run_feats(c)
        X, names = design(c, f)
        cand = (c.ln >= 2) & (c.ln <= 16)
        cand[c.prun] = False
        y = np.load(f'out/greedy_removed_{i:03d}_{tag}.npy').astype(float)
        ctx[i] = (c, X, cand)
        if i in fit:
            Xs.append(X[cand]); ys.append(y[cand])
    X = np.concatenate(Xs); y = np.concatenate(ys)
    beta, *_ = np.linalg.lstsq(X, y, rcond=None)
    top = np.argsort(-np.abs(beta))[:12]
    print('# top coefficients:', ', '.join(f'{names[k]}={beta[k]:+.3f}' for k in top))
    msum = {}
    res = {}
    for th in (0.3, 0.4, 0.5, 0.6, 0.7, 0.8):
        for grp, ids in (('fit', fit), ('held', held)):
            tot = 0.0; m8 = 0; dm = 0; runs = 0
            for i in ids:
                c, Xi, cand = ctx[i]
                rm = cand & (Xi @ beta > th)
                net, d, m = exact(c, rm, step, p1)
                tot += net; m8 += m; dm += d['d_m']; runs += int(rm.sum())
            res[(th, grp)] = (tot, m8, dm, runs)
    for th in (0.3, 0.4, 0.5, 0.6, 0.7, 0.8):
        a = res[(th, 'fit')]; b = res[(th, 'held')]
        print(json.dumps(dict(theta=th, fit_net_ns=round(a[0]), fit_x1_ms=round(a[0] * 26567581 / a[1] / 1e6, 2), fit_dm_pct=round(100 * a[2] / a[1], 1),
                              held_net_ns=round(b[0]), held_x1_ms=round(b[0] * 26567581 / b[1] / 1e6, 2), held_dm_pct=round(100 * b[2] / b[1], 1),
                              held_runs=b[3])))


if __name__ == '__main__':
    step = float(sys.argv[1]); p1 = int(sys.argv[2])
    fit = [int(x) for x in sys.argv[3].split(',')]
    held = [int(x) for x in sys.argv[4].split(',')]
    main(step, p1, fit, held)
