"""R4 lyndon-thin-predictor, step 5 (ANALYSIS ONLY): the run-only policy upper bound of bound.py, split into a
'tables' pass (fit blocks -> per-cell oracle value / false-group counts) and an 'apply' pass (held-out blocks),
so that fit and held-out sets of up to 8 blocks each can be combined across scripts.

UB(W) = sum_{g in O cap W} contrib_g - P1 * #(free-gated groups not in O cap W, for paid-feature cells)
        - PCMIN * #(gated non-oracle groups) - GATE_NS * #(thin runs w 2-16)
(see bound.py).  Paid-feature cells: lf step-1 landing (P1 = PC, one LF interval step); band-space first lookup
'bs1' (does G_0 co-travel to a retained landing: I-order merge of thin runs against sealed bands, P1 = 0.282 ns =
map/prices.md s5 cmp32_avx2 per run, the cheapest per-run catalogue price; non-oracle passes then pay the D->run
lookup PCMIN = 2.85).
usage: python3 cells.py tables NPZDIR OUT.npz id...      python3 cells.py apply NPZDIR T1.npz [T2.npz ...] -- id...
"""
import sys
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from bound import prep, cls_dprev, cls_nb, GATE_NS  # noqa: E402
from core import M_X1  # noqa: E402

MERGE_NS = 0.282
# arm key, PCMIN (cheapest rejection of a gated non-oracle group)
ARMS = {'lf1.43': 1.43, 'lf2.85': 2.85, 'lf5.4': 5.4, 'lf7.9': 7.9, 'bs5.7': 2.85,
        'lf1.43p': 1.43, 'lf2.85p': 2.85, 'lf5.4p': 5.4, 'lf7.9p': 7.9}


def s1(z):
    return np.where(~z['Fin'][1], 0, np.where(z['ln_land'][1] > 16, 3, np.where(z['ln_land'][1] == z['w'], 2, 1)))


# family -> (cell function, paid evaluation price P1 or None, arms it applies to)
FAM = {
    'w': (lambda z: z['w'], None, None),
    'w x byte': (lambda z: z['w'] * 256 + z['c'], None, None),
    'w x nb': (lambda z: z['w'] * 4 + cls_nb(z), None, None),
    'w x dprev': (lambda z: z['w'] * 8 + cls_dprev(z['dprev']), None, None),
    'w x byte x dprev': (lambda z: (z['w'] * 256 + z['c']) * 8 + cls_dprev(z['dprev']), None, None),
    'w x step1 (paid PC)': (lambda z: z['w'] * 4 + s1(z), 'PC', ('lf1.43', 'lf2.85', 'lf5.4', 'lf7.9', 'lf1.43p', 'lf2.85p', 'lf5.4p', 'lf7.9p')),
    'w x byte x step1 (paid PC)': (lambda z: (z['w'] * 256 + z['c']) * 4 + s1(z), 'PC',
                                   ('lf1.43', 'lf2.85', 'lf5.4', 'lf7.9', 'lf1.43p', 'lf2.85p', 'lf5.4p', 'lf7.9p')),
    'w x bs1 (paid merge)': (lambda z: z['w'] * 4 + (z['kret'] >= 1).astype(int), MERGE_NS, ('bs5.7',)),
    'w x byte x bs1 (paid merge)': (lambda z: (z['w'] * 256 + z['c']) * 4 + (z['kret'] >= 1).astype(int),
                                    MERGE_NS, ('bs5.7',)),
}


def tables(d, out, ids):
    blocks = [prep(d, i) for i in ids]
    res = {'m': sum(int(z['m']) for z in blocks), 'nthin': sum(len(z['w']) for z in blocks)}
    for fam, (fn, _, _) in FAM.items():
        for arm in ARMS:
            acc = {}
            for z in blocks:
                c = fn(z)
                cv = z['contrib'][arm]
                o = cv > 0
                u, inv = np.unique(c, return_inverse=True)
                for name, val in (('V', cv), ('F', (~o).astype(float)), ('N', np.ones(len(c))), ('NO', o.astype(float))):
                    s = np.bincount(inv, weights=val)
                    for a, b in zip(u.tolist(), s.tolist()):
                        acc.setdefault(a, [0.0, 0.0, 0.0, 0.0])
                        acc[a][('V', 'F', 'N', 'NO').index(name)] += b
            keys = np.array(sorted(acc), np.int64)
            res[f'{fam}|{arm}|keys'] = keys
            res[f'{fam}|{arm}|vals'] = np.array([acc[k] for k in keys.tolist()], float).reshape(-1, 4)
        res['oracle|' + '|'.join(ARMS)] = np.array([sum(float(z['contrib'][a].sum()) for z in blocks) for a in ARMS])
    np.savez_compressed(out, **res)
    print(f'tables for {ids}: m {res["m"]}, thin groups {res["nthin"]} -> {out}')


def choose(tab, fam, arm, pcmin, p1):
    keys = tab[f'{fam}|{arm}|keys']
    vals = tab[f'{fam}|{arm}|vals']
    V, Fc, N, NO = vals.T
    keep = V > pcmin * Fc
    if p1 is None:
        return set(keys[keep].tolist())
    chosen = set()
    wb = np.array([int(k) // 4 if 'step1' in fam or 'bs1' in fam else 0 for k in keys])  # free-gate class
    for g in np.unique(wb):
        sel = wb == g
        kk = sel & keep
        gain = float((V[kk] - pcmin * Fc[kk]).sum())
        if gain - p1 * float(N[sel].sum() - NO[kk].sum()) > 0:
            chosen |= set(keys[kk].tolist())
    return chosen


def apply(d, tabfiles, ids):
    tabs = [dict(np.load(f)) for f in tabfiles]
    # merge tables
    tab = {}
    for fam in FAM:
        for arm in ARMS:
            acc = {}
            for t in tabs:
                for k, v in zip(t[f'{fam}|{arm}|keys'].tolist(), t[f'{fam}|{arm}|vals']):
                    acc[k] = acc.get(k, np.zeros(4)) + v
            ks = np.array(sorted(acc), np.int64)
            tab[f'{fam}|{arm}|keys'] = ks
            tab[f'{fam}|{arm}|vals'] = np.array([acc[k] for k in ks.tolist()]).reshape(-1, 4)
    mfit = sum(int(t['m']) for t in tabs)
    ofit = sum(t['oracle|' + '|'.join(ARMS)] for t in tabs) * M_X1 / mfit / 1e6
    blocks = [prep(d, i) for i in ids]
    mh = sum(int(z['m']) for z in blocks)
    sc = M_X1 / mh / 1e6
    print(f'fit tables {tabfiles} (m {mfit}); held-out blocks {ids} (m {mh}, scale {M_X1 / mh:.2f})')
    print('arm\tfamily\toracle_fit_x233\toracle_held_x233\tUB_held(fit-chosen cells)\tUB_held(in-sample cells)\t'
          'gated W\toracle O\tO in W\tprecision\trecall\tvalue-recall\tfree-gated paying P1')
    for ai, (arm, pcmin) in enumerate(ARMS.items()):
        oh = sum(float(z['contrib'][arm].sum()) for z in blocks) * sc
        for fam, (fn, p1s, arms) in FAM.items():
            if arms is not None and arm not in arms:
                continue
            p1 = None if p1s is None else (pcmin if p1s == 'PC' else p1s)
            chosen = choose(tab, fam, arm, pcmin, p1)
            # in-sample (held-out labels) optimum: tables from the held-out blocks themselves
            hz = {}
            for z in blocks:
                c = fn(z)
                cv = z['contrib'][arm]
                o = cv > 0
                for k, v, f_, no in zip(c.tolist(), cv.tolist(), (~o).tolist(), o.tolist()):
                    a = hz.setdefault(k, [0.0, 0.0, 0.0, 0.0])
                    a[0] += v; a[1] += f_; a[2] += 1; a[3] += no
            ks = np.array(sorted(hz), np.int64)
            htab = {f'{fam}|{arm}|keys': ks, f'{fam}|{arm}|vals': np.array([hz[k] for k in ks.tolist()]).reshape(-1, 4)}
            chosen_h = choose(htab, fam, arm, pcmin, p1)
            out = []
            for ch in (chosen, chosen_h):
                tot = 0.0
                nW = nO = nOW = nfree = 0
                vO = vOW = 0.0
                for z in blocks:
                    c = fn(z)
                    cv = z['contrib'][arm]
                    o = cv > 0
                    inW = np.isin(c, list(ch)) if ch else np.zeros(len(c), bool)
                    cost = pcmin * float((inW & ~o).sum())
                    if p1 is not None:
                        free = np.isin(c // 4, list({k // 4 for k in ch})) if ch else np.zeros(len(c), bool)
                        cost += p1 * float((free & ~(inW & o)).sum())
                        nfree += int(free.sum())
                    tot += float(cv[inW & o].sum()) - cost - GATE_NS * len(c)
                    nW += int(inW.sum()); nO += int(o.sum()); nOW += int((inW & o).sum())
                    vO += float(cv[o].sum()); vOW += float(cv[inW & o].sum())
                out.append((tot * sc, nW, nO, nOW, vO, vOW, nfree))
            u, nW, nO, nOW, vO, vOW, nfree = out[0]
            print(f'{arm}\t{fam}\t{ofit[ai]:.2f}\t{oh:.2f}\t{u:.2f}\t{out[1][0]:.2f}\t{nW}\t{nO}\t{nOW}\t'
                  f'{100 * nOW / max(nW, 1):.1f}%\t{100 * nOW / max(nO, 1):.1f}%\t{100 * vOW / max(vO, 1e-9):.1f}%\t'
                  f'{nfree if p1 is not None else "-"}', flush=True)


if __name__ == '__main__':
    if sys.argv[1] == 'tables':
        tables(sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
    else:
        a = sys.argv[3:]
        k = a.index('--')
        apply(sys.argv[2], a[:k], [int(x) for x in a[k + 1:]])
