"""R4 lyndon-thin-predictor, step 4 (ANALYSIS ONLY): upper bound on ANY run-only selection policy.

Every policy has the form: Pass-1 features gate a set W of thin groups; each gated group is walked at least one
interval step (the excision needs G_l, so a group cannot be accepted or rejected on Pass-1 data alone beyond the
gate); oracle groups inside W contribute at most their oracle-greedy contribution (credit of new rows minus
excision, copies and their own walk); every non-oracle gated group costs at least one step PCMIN.  So
  UB(W) = sum_{g in O cap W} contrib_g  -  PCMIN * |W minus O|  -  GATE_NS * (#thin runs w 2-16)
is an upper bound on the realised net of every policy whose pre-walk information is the gate's features.
For gates that use the first interval step (landing of G_1), all groups of the free gate pay that step and
non-oracle groups that pass it pay at least one more.
Cells: free features (w; w x byte; w x L-neighbour class; w x same-byte-predecessor distance class).
The optimal cell set is fitted on fit blocks (include a cell iff its oracle value > PCMIN x its false groups)
and applied to held-out blocks; the in-sample optimum on held-out (cells chosen on held-out itself) is also
reported as an even more favourable bound.
usage: python3 bound.py NPZDIR fit_ids -- held_ids
"""
import sys
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from core import greedy, prefix_oracle, B, M_X1  # noqa: E402
import os
PREFIX = os.environ.get('PREFIX', '1') == '1'

VV, KC = 3.38, 9.4
GATE_NS = 0.175      # map/prices.md s5 cmp8_ssse3 0.175 ns/run, one fused compare per thin run (w 2-16)
ARMS = (('lf', 1.43, 1.43), ('lf', 2.85, 2.85), ('lf', 5.4, 5.4), ('lf', 7.9, 7.9), ('bs', 5.7, 2.85))


def prep(d, i):
    z = dict(np.load(f'{d}/blk{i:03d}.npz'))
    b = B.load(i)
    st, ln, by = b.runs()
    idx = z['idx']
    # same-byte predecessor run (Pass-1 state: last run index seen per byte): distance in runs, its width
    nr = len(st)
    prev = np.full(nr, -1, np.int64)
    order = np.lexsort((np.arange(nr), by))          # runs grouped by byte, L order inside
    sb = by[order]
    same = np.r_[False, sb[1:] == sb[:-1]]
    prev[order[same]] = order[np.flatnonzero(same) - 1]
    pv = prev[idx]
    z['dprev'] = np.where(pv >= 0, idx - pv, 10 ** 6)
    z['wprev'] = np.where(pv >= 0, ln[np.maximum(pv, 0)], 0)
    w = z['w']
    fr = (w - 1) / w
    z['contrib'] = {}
    for kind, pc, _ in ARMS:
        wc = pc * (z['ell'] if kind == 'lf' else z['kret']).astype(float)
        acc, nrr, cov, con = greedy(int(z['n']), z['cand'], z['rem'], fr, w, wc, z['GG'], z['RR'], VV, KC, 23.4,
                                    excl=z['pin'], return_contrib=True)
        cv = np.zeros(len(w))
        cv[acc] = con
        z['contrib'][kind + str(pc)] = cv
        if PREFIX:
            z['contrib'][kind + str(pc) + 'p'] = prefix_oracle(int(z['n']), z['cand'], w, z['ell'], z['kret'],
                                                               z['pin'], z['GG'], z['RR'], z['TT'], kind, pc,
                                                               VV, KC, 23.4)
    return z


def cls_dprev(x):
    return np.digitize(x, [2, 4, 16, 64, 256, 10 ** 6 - 1])


def cls_nb(z):
    return (z['nb_l'] > 16).astype(int) + 2 * (z['nb_r'] > 16).astype(int)


CELLS = {
    'w': lambda z: z['w'],
    'w x byte': lambda z: z['w'] * 256 + z['c'],
    'w x nb': lambda z: z['w'] * 4 + cls_nb(z),
    'w x dprev': lambda z: z['w'] * 8 + cls_dprev(z['dprev']),
    'w x byte x dprev': lambda z: (z['w'] * 256 + z['c']) * 8 + cls_dprev(z['dprev']),
    # first interval step (paid): straddle / thin / tunnel / thick landing of G_1
    'w x step1': lambda z: z['w'] * 4 + np.where(~z['Fin'][1], 0, np.where(z['ln_land'][1] > 16, 3,
                                                                      np.where(z['ln_land'][1] == z['w'], 2, 1))),
    'w x step1 x step2': lambda z: (z['w'] * 4 + np.where(~z['Fin'][1], 0, np.where(z['ln_land'][1] > 16, 3,
                                    np.where(z['ln_land'][1] == z['w'], 2, 1)))) * 4 +
                                   np.where(~z['Fin'][2], 0, np.where(z['ln_land'][2] > 16, 3,
                                            np.where(z['ln_land'][2] == z['ln_land'][1], 2, 1))),
}
PAID_STEPS = {'w x step1': 1, 'w x step1 x step2': 2}


def tables(blocks, key, cellfn):
    V, Fc, N, NO = {}, {}, {}, {}
    for z in blocks:
        c = cellfn(z)
        cv = z['contrib'][key]
        o = cv > 0
        for arr, val in ((V, cv), (Fc, (~o).astype(float)), (N, np.ones(len(c))), (NO, o.astype(float))):
            u, inv = np.unique(c, return_inverse=True)
            s = np.bincount(inv, weights=val)
            for a, b in zip(u, s):
                arr[a] = arr.get(a, 0.0) + b
    return V, Fc, N, NO


def ub(blocks, key, cellfn, chosen, pcmin, paid):
    """realised upper bound on blocks for the chosen cell set."""
    tot = 0.0
    nW = nO = nOW = nfree = 0
    vO = vOW = 0.0
    for z in blocks:
        c = cellfn(z)
        cv = z['contrib'][key]
        o = cv > 0
        inW = np.isin(c, list(chosen)) if chosen else np.zeros(len(c), bool)
        # free gate for paid-step cells: w-part of the cell (all w >= 2 groups whose w-cell is used) pay `paid` steps
        if paid:
            wsel = set(int(x) // (4 ** paid) for x in chosen)
            Wfree = np.isin(z['w'], list(wsel))
            steps = np.minimum(paid, np.maximum(z['ell'], 1))
            cost = pcmin * float(steps[Wfree & ~(inW & o)].sum()) + pcmin * float((inW & ~o).sum())
            nfree += int(Wfree.sum())
        else:
            cost = pcmin * float((inW & ~o).sum())
        tot += float(cv[inW & o].sum()) - cost - GATE_NS * len(c)
        nW += int(inW.sum()); nO += int(o.sum()); nOW += int((inW & o).sum())
        vO += float(cv[o].sum()); vOW += float(cv[inW & o].sum())
    return tot, nW, nO, nOW, vO, vOW, nfree


def main(d, fit, held):
    F = [prep(d, i) for i in fit]
    H = [prep(d, i) for i in held]
    mF = sum(int(z['m']) for z in F)
    mH = sum(int(z['m']) for z in H)
    scF, scH = M_X1 / mF / 1e6, M_X1 / mH / 1e6
    print(f'fit {fit} (scale {M_X1 / mF:.2f}) held {held} (scale {M_X1 / mH:.2f}); gate {GATE_NS} ns per thin run')
    print('arm\tcells\toracle_fit\tUB_fit(in-sample)\toracle_held\tUB_held(fit cells)\tUB_held(in-sample cells)\t'
          'held: gated W, oracle O, O in W, precision, recall, value-recall')
    for kind, pc, pcmin in ARMS:
        key = kind + str(pc)
        oF = sum(float(z['contrib'][key].sum()) for z in F) * scF
        oH = sum(float(z['contrib'][key].sum()) for z in H) * scH
        for cname, fn in CELLS.items():
            if cname in PAID_STEPS and kind != 'lf':
                continue
            paid = PAID_STEPS.get(cname, 0)
            res = []
            for blocks, sc in ((F, scF), (H, scH)):
                V, Fc, N, NO = tables(blocks, key, fn)
                if paid:
                    # choose cells inside each w: a cell is kept iff its value beats the false groups' extra step;
                    # then keep a w-class only if the kept cells pay for every group of the w-class's paid steps
                    chosen = set()
                    for wv in range(2, 17):
                        cells = [k for k in V if int(k) // (4 ** paid) == wv]
                        keep = [k for k in cells if V[k] > pcmin * Fc[k]]
                        gain = sum(V[k] - pcmin * Fc[k] for k in keep)
                        allN = sum(N[k] for k in cells)
                        allOkept = sum(NO[k] for k in keep)
                        if gain - pcmin * paid * (allN - allOkept) > 0:
                            chosen |= set(keep)
                else:
                    chosen = {k for k in V if V[k] > pcmin * Fc[k]}
                res.append(chosen)
            chosenF, chosenH = res
            uF = ub(F, key, fn, chosenF, pcmin, paid)
            uHf = ub(H, key, fn, chosenF, pcmin, paid)
            uHh = ub(H, key, fn, chosenH, pcmin, paid)
            tot, nW, nO, nOW, vO, vOW, nfree = uHf
            print(f'{kind} PC={pc}\t{cname}\t{oF:.2f}\t{uF[0] * scF:.2f}\t{oH:.2f}\t{tot * scH:.2f}\t{uHh[0] * scH:.2f}\t'
                  f'{nW} {nO} {nOW} {100 * nOW / max(nW, 1):.1f}% {100 * nOW / max(nO, 1):.1f}% '
                  f'{100 * vOW / max(vO, 1e-9):.1f}%' + (f' (free-gated paying {paid} step(s): {nfree})' if paid else ''),
                  flush=True)


if __name__ == '__main__':
    a = sys.argv[2:]
    k = a.index('--')
    main(sys.argv[1], [int(x) for x in a[:k]], [int(x) for x in a[k + 1:]])
