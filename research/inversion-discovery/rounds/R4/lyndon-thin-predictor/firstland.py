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
        base = MERGE + LOOK * (z['kret'] >= 1)
        res['m'] += int(z['m'])
        res['nthin'] += len(c)
        for k, v, f, bc in zip(c[gated].tolist(), cv[gated].tolist(), (~o)[gated].tolist(), base[gated].tolist()):
            a = res['cells'].setdefault(str(k), [0.0, 0.0, 0.0, 0.0])
            a[0] += v          # oracle value
            a[1] += f          # non-oracle groups
            a[2] += bc         # first-step cost of every gated group in the cell
            a[3] += 1
    json.dump(res, open(out, 'w'))
    print('dumped', ids)


def combine(ff, hf):
    F, H = json.load(open(ff)), json.load(open(hf))
    scH = M_X1 / H['m'] / 1e6
    scF = M_X1 / F['m'] / 1e6
    # per free-gate width: all gated groups of a chosen width pay the first step; inside, cells kept iff
    # value > 5.7 x false groups; a width is used iff its kept cells pay for all of its first steps
    def ub(T, chosen_w, chosen_c):
        v = 0.0
        for k, (val, fal, bc, n) in T['cells'].items():
            wv = int(k) // 40
            if wv in chosen_w:
                v -= bc
                if k in chosen_c:
                    v += val - 2 * LOOK * fal
        return v - GATE_NS * T['nthin']
    cw, cc = set(), set()
    for wv in range(2, 17):
        ks = [k for k in F['cells'] if int(k) // 40 == wv]
        kept = [k for k in ks if F['cells'][k][0] > 2 * LOOK * F['cells'][k][1]]
        gain = sum(F['cells'][k][0] - 2 * LOOK * F['cells'][k][1] for k in kept) - sum(F['cells'][k][2] for k in ks)
        if gain > 0:
            cw.add(wv)
            cc |= set(kept)
    print(f'fit {F["ids"]} -> held {H["ids"]}: chosen widths {sorted(cw)}, cells {len(cc)}')
    print(f'UB (band-space first-step information, perfect discrimination after ONE more band step): '
          f'fit {ub(F, cw, cc) * scF:.2f}, held {ub(H, cw, cc) * scH:.2f} ms x233 (bar 8.05); held oracle '
          f'{sum(c[0] for c in H["cells"].values()) * scH:.2f}')


if __name__ == '__main__' and sys.argv[1] != 'combine2':
    if sys.argv[1] == 'dump':
        dump(sys.argv[2], sys.argv[3], [int(x) for x in sys.argv[4:]])
    else:
        combine(sys.argv[2], sys.argv[3])


def combine2(ff, hf):
    """two-stage refinement: stage-1 cells (w, t1 class) from the merge alone decide whether the D->run lookup is
    done; stage-2 cells (w, t1, landing width, tunnel) decide whether to walk on (false passes pay 5.7)."""
    F, H = json.load(open(ff)), json.load(open(hf))
    scH, scF = M_X1 / H['m'] / 1e6, M_X1 / F['m'] / 1e6

    def s1(k):
        return int(k) // 8          # (w*5 + tc)

    def plan(T):
        st1 = {}
        for k, (val, fal, bc, n) in T['cells'].items():
            st1.setdefault(s1(k), []).append(k)
        chosen1, chosen2 = set(), set()
        for g, ks in st1.items():
            kept = [k for k in ks if T['cells'][k][0] > 2 * LOOK * T['cells'][k][1]]
            gain = sum(T['cells'][k][0] - 2 * LOOK * T['cells'][k][1] for k in kept) - \
                sum(T['cells'][k][2] - MERGE * T['cells'][k][3] for k in ks)     # D->run lookups of the stage-1 cell
            if gain > 0:
                chosen1.add(g)
                chosen2 |= set(kept)
        return chosen1, chosen2

    def ub(T, c1, c2):
        v = 0.0
        wm = {g // 5 for g in c1}            # widths whose runs are merged against the bands
        for k, (val, fal, bc, n) in T['cells'].items():
            if int(k) // 40 in wm:
                v -= MERGE * n                # every gated thin run of a used width is merged against the bands
            if s1(k) in c1:
                v -= bc - MERGE * n           # its D->run lookup (co-travelling groups)
                if k in c2:
                    v += val - 2 * LOOK * fal
        return v - GATE_NS * T['nthin']
    c1, c2 = plan(F)
    h1, h2 = plan(H)
    print(f'two-stage (merge info, then first-landing info; perfect discrimination after one more band step): '
          f'fit {ub(F, c1, c2) * scF:.2f}, held {ub(H, c1, c2) * scH:.2f} (in-sample held {ub(H, h1, h2) * scH:.2f}) '
          f'ms x233; stage-1 cells {len(c1)}, stage-2 cells {len(c2)}')
    # and the most favourable version: perfect discrimination right after the D->run lookup (no further step)
    def ub0(T, c1):
        v = 0.0
        wm = {g // 5 for g in c1}
        for k, (val, fal, bc, n) in T['cells'].items():
            if int(k) // 40 in wm:
                v -= MERGE * n
            if s1(k) in c1:
                v += val - (bc - MERGE * n)
        return v - GATE_NS * T['nthin']
    best1 = set()
    st1 = {}
    for k, cvals in F['cells'].items():
        a = st1.setdefault(s1(k), [0.0, 0.0])
        a[0] += cvals[0]
        a[1] += cvals[2] - MERGE * cvals[3]
    best1 = set()
    for wv in range(2, 17):
        gs = [g for g in st1 if g // 5 == wv]
        kept = [g for g in gs if st1[g][0] > st1[g][1]]
        mcost = MERGE * sum(c[3] for k, c in F['cells'].items() if int(k) // 40 == wv)
        if sum(st1[g][0] - st1[g][1] for g in kept) - mcost > 0:
            best1 |= set(kept)
    print(f'perfect discrimination right after the first landing lookup (no further step): fit {ub0(F, best1) * scF:.2f}, '
          f'held {ub0(H, best1) * scH:.2f} ms x233')


if __name__ == '__main__' and sys.argv[1] == 'combine2':
    combine2(sys.argv[2], sys.argv[3])
