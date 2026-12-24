"""R4 lyndon-thin-predictor, step 3 (ANALYSIS ONLY): fit run-only selection policies on fit blocks, evaluate them on
held-out blocks with every walk step, false inclusion and miss charged.  Reads oracle.py's npz.

Decoder policy pi = (gate, sequential test, cap):
  gate      : Pass-1 features only: w >= WLO and (optionally) byte in a fitted 'rich' byte class; primary-chain
              groups excluded (detected during the walk by one compare per step; excluded from credit).
  walk      : the exact T4/T5 chain walk from G_0 (LF interval steps; or band-space steps = retained steps).
  test      : at LF checkpoints k in KCHK with k >= KS and k < l: continue iff kret(k) >= ceil(A*k - Bt);
              a failed test abandons the walk at k (the walked prefix is excised if it pays: prefix excision is
              exact, T5 with G_k in place of G_l).
  cap       : stop at step CAP (prefix excision if it pays).
  accept    : VV*rem_new(prefix)*fr > C0 + KC*(w-1)   (walk cost already sunk; union-aware in L order).
Charged: gate evaluation GATE_NS per thin run (w 2..16), walk steps at PC (lf) or PCB per band step (bs),
C0 + KC*(w-1) per accepted group, credit VV per removed visit x (w-1)/w (the R1 check's model).
usage: python3 predict.py NPZDIR fit_ids -- held_ids
"""
import sys
import itertools
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import KCHK, M_X1  # noqa: E402

VV, KC = 3.38, 9.4
GATE_NS = 0.175          # map/prices.md s5 cmp8_ssse3 0.175 ns/run (catalogue, i9 1T): one fused compare per thin run
ARMS = (('lf', 1.43), ('lf', 2.85), ('lf', 7.9), ('bs', 5.7))
INF = 10 ** 9


def load(d, ids):
    out = []
    for i in ids:
        z = dict(np.load(f'{d}/blk{i:03d}.npz'))
        G = len(z['w'])
        cand = z['cand']
        GG, TT = z['GG'], z['TT']
        # prefix rem at checkpoints and at l, for candidates (others can never pay)
        remat = np.zeros((len(KCHK) + 1, G), np.int64)
        lo = np.searchsorted(GG, cand, 'left')
        hi = np.searchsorted(GG, cand, 'right')
        for j, k in enumerate(KCHK):
            # number of pairs of cand group with TT <= k
            c = np.zeros(len(GG) + 1, np.int64)
            c[1:] = np.cumsum(TT <= k)
            remat[j, cand] = c[hi] - c[lo]
        remat[-1] = z['rem']
        z['remat'] = remat
        z['id'] = i
        out.append(z)
    return out


def stop_steps(z, WLO, rich, KS, A, Bt, CAP):
    """gated mask, stop step s*, index j* into KCHK (or -1 = natural end), kret at stop."""
    w, ell, kat = z['w'], z['ell'], z['kat']
    gated = (w >= WLO) & ~z['pin']
    if rich is not None:
        gated &= rich[z['c']]
    th = np.ceil(A * KCHK - Bt)
    testk = (KCHK >= KS)[:, None] & (KCHK[:, None] < ell[None, :])
    fail = testk & (kat < th[:, None])
    capk = (KCHK[:, None] >= CAP) & (KCHK[:, None] < ell[None, :])
    ev = fail | capk
    any_ev = ev.any(0)
    jst = np.where(any_ev, ev.argmax(0), -1)
    sstar = np.where(any_ev, KCHK[np.maximum(jst, 0)], ell)
    kst = np.where(any_ev, kat[np.maximum(jst, 0), np.arange(len(w))], z['kret'])
    rst = np.where(any_ev, z['remat'][np.maximum(jst, 0), np.arange(len(w))], z['rem'])
    return gated, sstar, kst, rst


def evaluate(z, pol, kind, pc, s=0.0, union=False):
    WLO, rich, KS, A, Bt, CAP = pol
    w = z['w']
    fr = (w - 1) / w
    C0 = 23.4 + s * 3.34
    gated, sstar, kst, rst = stop_steps(z, WLO, rich, KS, A, Bt, CAP)
    walk = (pc * sstar) if kind == 'lf' else (pc * np.maximum(kst, 1))
    walk_ns = float(walk[gated].sum())
    acc = gated & (VV * rst * fr > C0 + KC * (w - 1))
    if not union:
        credit = VV * float((rst * fr)[acc].sum())
        newrows = float((rst * fr)[acc].sum())
    else:
        # exact union-aware credit in L order (idx order), prefix rows only
        GG, RR, TT = z['GG'], z['RR'], z['TT']
        cov = np.zeros(int(z['n']), bool)
        newrows = 0.0
        acc_ids = np.flatnonzero(acc)
        lo = np.searchsorted(GG, acc_ids, 'left')
        hi = np.searchsorted(GG, acc_ids, 'right')
        keep = np.zeros(len(w), bool)
        for a, l0, h0 in zip(acc_ids, lo, hi):
            rr = RR[l0:h0][TT[l0:h0] <= sstar[a]]
            new = rr[~cov[rr]]
            if VV * len(new) * fr[a] > C0 + KC * (w[a] - 1):
                cov[new] = True
                newrows += len(new) * fr[a]
                keep[a] = True
        acc = keep
        credit = VV * newrows
    ex_ns = C0 * int(acc.sum()) + KC * float((w[acc] - 1).sum())
    gate_ns = GATE_NS * len(w)
    net = credit - ex_ns - walk_ns - gate_ns
    return dict(net=net, credit=credit, ex=ex_ns, walk=walk_ns, gate=gate_ns, ngated=int(gated.sum()),
                nacc=int(acc.sum()), acc=acc, gated=gated, steps=float((sstar if kind == 'lf' else
                                                                      np.maximum(kst, 1))[gated].sum()),
                newrows=newrows)


def rich_class(blocks, armkey, factor=1.5, minc=50):
    cs = np.zeros(256)
    ca = np.zeros(256)
    for z in blocks:
        sel = np.zeros(len(z['w']), bool)
        sel[z['acc_' + armkey]] = True
        k = z['w'] >= 3
        cs += np.bincount(z['c'][sel & k], minlength=256)
        ca += np.bincount(z['c'][k], minlength=256)
    rate = cs.sum() / ca.sum()
    return (ca >= minc) & (cs / np.maximum(ca, 1) >= factor * rate)


def policies(rich):
    for WLO, rc, KS, A, Bt, CAP in itertools.product((2, 3, 4, 6, 9), (None, rich), (1, 2, 4, 8, 16),
                                                     (0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6),
                                                     (0.0, 1.0, 2.0, 4.0), (64, 256, 1024, INF)):
        yield (WLO, rc, KS, A, Bt, CAP)


def prec_rec(blocks, res, armkey, field):
    tp = sel = pos = 0
    vtp = vpos = 0.0
    for z, r in zip(blocks, res):
        o = np.zeros(len(z['w']), bool)
        o[z['acc_' + armkey]] = True
        p = r[field]
        tp += int((p & o).sum())
        sel += int(p.sum())
        pos += int(o.sum())
        w = z['w']
        v = VV * z['rem'] * (w - 1) / w
        vtp += float(v[p & o].sum())
        vpos += float(v[o].sum())
    return tp / max(sel, 1), tp / max(pos, 1), vtp / max(vpos, 1e-9), sel, pos


def main(d, fit, held):
    F = load(d, fit)
    H = load(d, held)
    mF = sum(int(z['m']) for z in F)
    mH = sum(int(z['m']) for z in H)
    print(f'fit {fit} m {mF} (x233 scale {M_X1 / mF:.2f}); held-out {held} m {mH} (scale {M_X1 / mH:.2f})')
    print(f'thin runs w 2-16: fit {sum(len(z["w"]) for z in F)}, held {sum(len(z["w"]) for z in H)}; '
          f'gate {GATE_NS} ns each (map/prices.md s5 cmp8_ssse3)')
    # search: stop information depends only on (KS, A, Bt, CAP); gates and arms are cheap masks on top
    riches = {f'{k}_{p}_0.0': rich_class(F, f'{k}_{p}_0.0') for k, p in ARMS}
    best = {}
    for KS, A, Bt, CAP in itertools.product((1, 2, 4, 8, 16), (0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6),
                                             (0.0, 1.0, 2.0, 4.0), (64, 256, 1024, INF)):
        st = [stop_steps(z, 2, None, KS, A, Bt, CAP) for z in F]
        for kind, pc in ARMS:
            armkey = f'{kind}_{pc}_0.0'
            for WLO in (2, 3, 4, 6, 9):
                for rc in (None, riches[armkey]):
                    tot = 0.0
                    for z, (g0, sstar, kst, rst) in zip(F, st):
                        w = z['w']
                        fr = (w - 1) / w
                        gated = g0 & (w >= WLO)
                        if rc is not None:
                            gated &= rc[z['c']]
                        walk = (pc * sstar) if kind == 'lf' else (pc * np.maximum(kst, 1))
                        acc = gated & (VV * rst * fr > 23.4 + KC * (w - 1))
                        tot += (VV * (rst * fr)[acc].sum() - 23.4 * acc.sum() - KC * (w[acc] - 1).sum()
                                - walk[gated].sum() - GATE_NS * len(w))
                    if armkey not in best or tot > best[armkey][0]:
                        best[armkey] = (tot, (WLO, rc, KS, A, Bt, CAP))
    for kind, pc in ARMS:
        armkey = f'{kind}_{pc}_0.0'
        pol = best[armkey][1]
        best_arm = best[armkey]
        print(f'\n=== arm {kind} PC={pc} ns/step (s=0): best fitted policy WLO={pol[0]} byteclass='
              f'{"rich(" + str(int(pol[1].sum())) + " bytes)" if pol[1] is not None else "all"} KS={pol[2]} '
              f'A={pol[3]} B={pol[4]} CAP={pol[5] if pol[5] < INF else "none"}  (fit standalone net '
              f'{best_arm[0] / 1e6 * M_X1 / mF:.2f} ms x233)')
        for name, blocks, mm in (('fit', F, mF), ('held', H, mH)):
            for s in (0.0, 5.5, 11.0):
                res = [evaluate(z, pol, kind, pc, s, union=True) for z in blocks]
                sc = M_X1 / mm / 1e6
                net = sum(r['net'] for r in res) * sc
                parts = {k: sum(r[k] for r in res) * sc for k in ('credit', 'ex', 'walk', 'gate')}
                # oracle (same arm and s) for reference, union-aware greedy from oracle.py labels
                ok = f'{kind}_{pc}_{s}'
                P, R, VR, nsel, npos = prec_rec(blocks, res, ok, 'acc')
                Pg, Rg, VRg, ng, _ = prec_rec(blocks, res, ok, 'gated')
                print(f'  {name} s={s}: realised net {net:.2f} ms x233 = credit {parts["credit"]:.2f} - excision '
                      f'{parts["ex"]:.2f} - walk {parts["walk"]:.2f} - gate {parts["gate"]:.2f} | walked groups '
                      f'{ng} ({sum(r["steps"] for r in res):.0f} steps), accepted {nsel}, oracle groups {npos} | '
                      f'walked-set precision {100 * Pg:.2f}% recall {100 * Rg:.1f}% | accepted-set precision '
                      f'{100 * P:.1f}% recall {100 * R:.1f}% value-recall {100 * VR:.1f}%')
    # requested feature predictors (no walk charged): precision/recall vs oracle, fit and held
    print('\n=== precision / recall of single run-only feature predictors vs oracle set (arm lf_2.85_0.0 and bs_5.7_0.0)')
    for armkey in ('lf_2.85_0.0', 'bs_5.7_0.0', 'lf_1.43_0.0'):
        for name, blocks in (('fit', F), ('held', H)):
            rows = []
            for fname, fn in (
                    ('w>=3', lambda z: z['w'] >= 3),
                    ('w>=9', lambda z: z['w'] >= 9),
                    ('step1: G1 inside a run (l>=2)', lambda z: z['Fin'][1]),
                    ('step1: G1 in thin run', lambda z: z['Fin'][1] & (z['ln_land'][1] <= 16)),
                    ('step1: G1 tunnel (whole run)', lambda z: z['Fin'][1] & (z['ln_land'][1] == z['w'])),
                    ('step1: G1 in thick run', lambda z: z['Fin'][1] & (z['ln_land'][1] > 16)),
                    ('w>=3 & step1 thin', lambda z: (z['w'] >= 3) & z['Fin'][1] & (z['ln_land'][1] <= 16)),
                    ('w>=3 & steps1,2 thin', lambda z: (z['w'] >= 3) & z['Fin'][1] & (z['ln_land'][1] <= 16)
                     & z['Fin'][2] & (z['ln_land'][2] <= 16)),
                    ('w>=3 & steps1,2,3 thin', lambda z: (z['w'] >= 3) & z['Fin'][1] & (z['ln_land'][1] <= 16)
                     & z['Fin'][2] & (z['ln_land'][2] <= 16) & z['Fin'][3] & (z['ln_land'][3] <= 16)),
                    ('w>=3 & kret(8)>=4', lambda z: (z['w'] >= 3) & (z['kat'][list(KCHK).index(8)] >= 4)),
                    ('w>=3 & kret(16)>=8', lambda z: (z['w'] >= 3) & (z['kat'][list(KCHK).index(16)] >= 8)),
                    ('w>=3 & kret(32)>=12', lambda z: (z['w'] >= 3) & (z['kat'][list(KCHK).index(32)] >= 12))):
                res = [dict(p=fn(z)) for z in blocks]
                P, R, VR, nsel, npos = prec_rec(blocks, res, armkey, 'p')
                rows.append(f'    {fname:34s} selected {nsel:6d} precision {100 * P:6.2f}% recall {100 * R:5.1f}% '
                            f'value-recall {100 * VR:5.1f}%  (oracle {npos})')
            print(f'  [{armkey}] {name}')
            print('\n'.join(rows))


if __name__ == '__main__':
    a = sys.argv[2:]
    k = a.index('--')
    main(sys.argv[1], [int(x) for x in a[:k]], [int(x) for x in a[k + 1:]])
