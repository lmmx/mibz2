"""R4 lyndon-thin-predictor, step 9 (ANALYSIS ONLY): band-space first-step information bound.

In band space the first band step of a gated thin run R costs an I-order merge lookup (0.282 ns, map/prices.md s5
cmp32_avx2) and, if R's rows co-travel to a retained landing, one D->run lookup (2.85 ns, P9.3 realised event).
It reveals: split before any landing (kret = 0), the LF distance t1 of the first retained landing (band word
length), the landing run's width and whether R's interval is the whole landing run (tunnel).  Cells = (w, t1 class,
landing width class, tunnel).  A gated non-oracle group that passes the cell test pays at least one more band step
(5.7 ns); oracle groups are credited their full oracle contribution (bs5.7 arm).
UB = sum_{O in chosen cells} contrib - sum_{gated} (0.282 + 2.85 [kret>=1]) - 5.7 #(non-oracle in chosen cells)
     - GATE_NS * thin runs.   Cells chosen on fit blocks.
usage: python3 firstland.py dump NPZDIR OUT.json id... ; python3 firstland.py combine FIT.json HELD.json
"""
import sys
import json
import numpy as np

sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/rounds/R4/lyndon-thin-predictor')
from bound import prep, GATE_NS  # noqa: E402
from core import B, M_X1  # noqa: E402

MERGE, LOOK = 0.282, 2.85


def first_landing(b, z):
    st, ln, _ = b.runs()
    lf = b.lf()
    run_of = np.repeat(np.arange(len(st), dtype=np.int64), ln)
    ret = b.open_retained()
    cret = np.concatenate(([0], np.cumsum(ret, dtype=np.int64)))
    idx = z['idx']
    G = len(idx)
    lo = st[idx].astype(np.int64)
    w = z['w']
    t1 = np.zeros(G, np.int64)
    wl = np.zeros(G, np.int64)
    tun = np.zeros(G, bool)
    done = np.zeros(G, bool)
    a = np.arange(G)
    t = 0
    while len(a):
        r0 = run_of[lo[a]]
        inside = run_of[lo[a] + w[a] - 1] == r0
        a = a[inside]
        if not len(a):
            break
        lo[a] = lf[lo[a]]
        t += 1
        c = cret[lo[a] + w[a]] - cret[lo[a]]
        hit = c > 0
        h = a[hit]
        r = run_of[lo[h]]
        t1[h] = t
        wl[h] = ln[r]
        tun[h] = (st[r] == lo[h]) & (ln[r] == w[h])
        done[h] = True
        a = a[~hit]
    return t1, wl, tun


def cls(z, t1, wl, tun):
    tc = np.digitize(t1, [1, 2, 4, 16])            # 0 = no landing; 1: t1=1; 2: 2-3; 3: 4-15; 4: >= 16
    wc = np.digitize(wl, [4, 8, 12])                # landing width class
    return ((z['w'] * 5 + tc) * 4 + wc) * 2 + tun.astype(int)


def dump(d, out, ids):
    res = {'m': 0, 'nthin': 0, 'ids': ids, 'cells': {}}
    for i in ids:
        z = prep(d, i)
        b = B.load(i)
        t1, wl, tun = first_landing(b, z)
        c = cls(z, t1, wl, tun)
        cv = z['contrib']['bs5.7']
        o = cv > 0
        gated = ~z['pin']
        cot = z['kret'] >= 1
        res['m'] += int(z['m'])
        res['nthin'] += len(c)
        for k, v, oo, cc in zip(c[gated].tolist(), cv[gated].tolist(), o[gated].tolist(), cot[gated].tolist()):
            a = res['cells'].setdefault(str(k), [0.0, 0.0, 0.0, 0.0])
            a[0] += v                      # oracle value (contrib prices the first band step at 2 lookups)
            a[1] += (not oo) and cc        # non-oracle co-travelling groups (pay the D->run lookup)
            a[2] += 1                      # gated groups (pay the merge)
            a[3] += oo                     # oracle groups (first I->band lookup replaced by the merge: +2.85)
    json.dump(res, open(out, 'w'))
    print('dumped', ids)


def W(k):
    return int(k) // 40


def S1(k):
    return int(k) // 8          # (w*5 + t1 class)


def ub(T, wset, c1, c2, extra):
    """wset: widths merged; c1: stage-1 cells (w, t1 class) whose co-travelling groups get the D->run lookup;
    c2: stage-2 cells accepted (non-oracle passes pay `extra` ns more); oracle groups outside c2 forfeit."""
    v = 0.0
    for k, (val, flk, n, no) in T['cells'].items():
        if W(k) in wset:
            v -= MERGE * n
        if S1(k) in c1:
            v -= LOOK * flk
            if k in c2:
                v += val + LOOK * no - extra * flk
    return v - GATE_NS * T['nthin']


def plan(T, extra, two_stage):
    """greedy per-width / per-stage-1-cell choice on table T (fit)"""
    wset, c1, c2 = set(), set(), set()
    for wv in range(2, 17):
        ks = [k for k in T['cells'] if W(k) == wv]
        g1 = {}
        for k in ks:
            g1.setdefault(S1(k), []).append(k)
        gain_w = -MERGE * sum(T['cells'][k][2] for k in ks)
        cw1, cw2 = set(), set()
        for g, kk in g1.items():
            keep = [k for k in kk if extra == 0 or T['cells'][k][0] + LOOK * T['cells'][k][3] > extra * T['cells'][k][1]]
            gg = sum(T['cells'][k][0] + LOOK * T['cells'][k][3] - extra * T['cells'][k][1] for k in keep) - \
                LOOK * sum(T['cells'][k][1] for k in kk)
            if gg > 0 or not two_stage:
                cw1.add(g)
                cw2 |= set(keep)
                gain_w += gg
        if gain_w > 0:
            wset.add(wv)
            c1 |= cw1
            c2 |= cw2
    return wset, c1, c2


def combine(ff, hf):
    F, H = json.load(open(ff)), json.load(open(hf))
    scH, scF = M_X1 / H['m'] / 1e6, M_X1 / F['m'] / 1e6
    scP = M_X1 / (H['m'] + F['m']) / 1e6
    print(f'fit {F["ids"]} -> held {H["ids"]}  (ms x233; bar 8.05)')
    for label, extra, two in (('perfect discrimination right after the first landing lookup, (w, t1)-chosen lookups', 0.0, True),
                              ('perfect discrimination right after the first landing lookup, w-gate only', 0.0, False),
                              ('first-landing cells, single stage; false passes pay one more band step', 2 * LOOK, False),
                              ('first-landing cells, two stage; false passes pay one more band step', 2 * LOOK, True)):
        P = plan(F, extra, two)
        uf, uh = ub(F, *P, extra), ub(H, *P, extra)
        Ph = plan(H, extra, two)
        print(f'{label}: widths {sorted(P[0])}; UB fit {uf * scF:.2f}, held {uh * scH:.2f}, pooled '
              f'{(uf + uh) * scP:.2f} (held in-sample {ub(H, *Ph, extra) * scH:.2f})')
    print(f'held oracle {sum(c[0] for c in H["cells"].values()) * scH:.2f}, fit oracle '
          f'{sum(c[0] for c in F["cells"].values()) * scF:.2f}')


if __name__ == '__main__':
    if sys.argv[1] == 'dump':
        dump(sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
    else:
        combine(sys.argv[2], sys.argv[3])
