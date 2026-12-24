#!/usr/bin/env python3
"""P11.1 principal recount: P10 prefix reuse (harness simulate_prb2 semantics) and SCATTER-FREE reuse variants.

Independent mirror of harness/src/bin/lane.rs Fsim::build (comps, fragments, pieces) and simulate_prb2 (frame cache,
prefix-min margins, partition-point restart).  Mechanism inputs only: maximal L runs + primary row.
Unbalanced pieces (one bisect per lookup); lookup counts are identical to the balanced kernel (one lookup per step).

Variants (all must emit IDENTICAL bands to P10: start, height, word length, terminal; asserted):
  p10      : exact per-step cache (cy, cp, cpm per depth) = what needs per-lane scatter in SIMD
  stairD   : only the prefix-min staircase is kept: points (d, v, state at d-1) where cpm strictly drops,
             at most D most-recent points per lane (fixed vector slots, updated by blends = no scatter);
             vlost = value of the deepest dropped point; restart needing a dropped point -> fresh walk (fallback)
  stairINF : unbounded staircase (memory stack; counts pushes/pops/max depth)
  *_c      : cache reset at every comp start (a lane owns whole comps)
Counts: own lookups (incl. terminal), lane-steps (own minus fresh literal bands, finished in refill, as R4/R5),
fresh / partial / full, fallbacks and the reused steps they lose, pushes (strict drops), pops, max staircase depth."""
import sys, json, time
from bisect import bisect_right
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B


def build(b):
    st, ln, by = b.runs()
    st = [int(v) for v in st]; ln = [int(v) for v in ln]; by = [int(v) for v in by]
    n, p = b.n, b.p
    cnt = [0] * 256
    for w, c in zip(ln, by):
        cnt[c] += w
    cbase = [0] * 257
    for c in range(256):
        cbase[c + 1] = cbase[c] + cnt[c]
    occ = [0] * 256
    comps, fr = [], []
    cs = ce = None
    for s, w, c in zip(st, ln, by):
        d0 = cbase[c] + occ[c]; occ[c] += w
        if w <= 16:
            if ce != s:
                if cs is not None:
                    comps.append((cs, ce))
                cs = s
            ce = s + w
        elif s <= p < s + w:
            a = p - s
            if a > 0:
                fr.append((s, d0, a, c))
            if cs is not None:
                comps.append((cs, ce))
            comps.append((p, p + 1))
            cs = ce = None
            if a + 1 < w:
                fr.append((p + 1, d0 + a + 1, w - a - 1, c))
        else:
            fr.append((s, d0, w, c))
            if cs is not None:
                comps.append((cs, ce))
            cs = ce = None
    if cs is not None:
        comps.append((cs, ce))
    fr.sort(key=lambda f: f[1])           # within a bucket d0 order == F order; buckets are d0-disjoint
    ends, adds, lfr = [], [], []
    fi = 0
    for c in range(256):
        lo, hi = cbase[c], cbase[c + 1]
        if lo == hi:
            continue
        at = lo
        while fi < len(fr) and fr[fi][1] < hi:
            pos, d0, w, _ = fr[fi]
            if d0 > at:
                ends.append(d0); adds.append(0); lfr.append(True)
            ends.append(d0 + w); adds.append(pos - d0); lfr.append(False)
            at = d0 + w; fi += 1
        if hi > at:
            ends.append(hi); adds.append(0); lfr.append(True)
    return comps, ends, adds, lfr


def sim(comps, ends, adds, lfr, D=None, reset=False, exact_cache=False):
    """D=None with exact_cache: P10 per-step cache.  D=int: staircase window; D=-1: unbounded staircase."""
    INF = 1 << 62
    st = dict(bands=0, own=0, lanesteps=0, fresh=0, partial=0, full=0, fallback=0, lost_reuse=0, pushes=0,
              pops=0, maxdepth=0, lit=0)
    out = []                      # (x, h, wordlen, terminal piece) per band
    # frame state
    x0 = 0; L = 0; c_term = False
    # exact cache
    cy, cp, cpm = [], [], []
    # staircase: lists of points (d, v, y_prev_frame, t_prev); root value v0; vlost
    pts = []; v0 = None; vlost = None; vfin = None; last_t = None
    for (cs, ce) in comps:
        if reset:
            x0 = 0; L = 0; c_term = False; cy, cp, cpm = [], [], []; pts = []; v0 = None; vlost = None
        x = cs
        while x < ce:
            g = x - x0
            # ---- restart decision
            if exact_cache:
                if L == 0 or cpm[0] < g:
                    j = 0
                else:
                    lo, hi = 0, L
                    while lo < hi:
                        mid = (lo + hi) // 2
                        if cpm[mid] >= g:
                            lo = mid + 1
                        else:
                            hi = mid
                    j = lo
                fallback = False
            else:
                fallback = False
                if L == 0 or v0 < g:
                    j = 0
                else:
                    # lowest kept point with v < g
                    i0 = None
                    for i in range(len(pts)):
                        if pts[i][1] < g:
                            i0 = i; break
                    if i0 is None:
                        j = -1 if (vlost is not None and vlost < g) else L
                    elif i0 == 0 and vlost is not None and vlost < g:
                        j = -1                  # restart point was dropped: fallback fresh
                    else:
                        j = pts[i0][0]
            if j == -1:
                fallback = True; j = 0
            own = 0
            if j == 0:
                st['fresh'] += 1
                if fallback:
                    st['fallback'] += 1
                x0 = x; g = 0; L = 0; c_term = False
                cy, cp, cpm = [], [], []
                st['pops'] += len(pts)
                pts = []; v0 = None; vlost = None
                y = x; t = bisect_right(ends, y)
                pm = INF
                prev = None
            elif j == L and c_term:
                st['full'] += 1
                fin = cpm[L - 1] if exact_cache else vfin
                h = min(ce - x - 1, fin - g) + 1
                assert h >= 1
                out.append((x, h, L, last_t))
                st['bands'] += 1
                x += h
                continue
            else:
                st['partial'] += 1
                if exact_cache:
                    del cy[j:]; del cp[j:]; del cpm[j:]
                    yr = cy[j - 1] + g; tr = cp[j - 1]; pm = cpm[j - 1]
                else:
                    pt = pts[i0]
                    yr = pt[2] + g; tr = pt[3]
                    pm = pts[i0 - 1][1] if i0 > 0 else (vlost if vlost is not None else v0)
                    st['pops'] += len(pts) - i0
                    del pts[i0:]
                L = j; c_term = False
                y = yr + adds[tr]; t = bisect_right(ends, y)
                prev = (yr, tr)
            # ---- own walk from depth L
            while True:
                own += 1
                mg = ends[t] - y - 1 + g
                if mg < pm:
                    if L > 0 and not exact_cache:
                        pts.append((L, mg, prev[0] - g, prev[1]))
                        st['pushes'] += 1
                        if D is not None and D >= 0 and len(pts) > D:
                            vlost = pts[0][1]; pts.pop(0)
                    pm = mg
                if L == 0:
                    v0 = pm
                if exact_cache:
                    cy.append(y - g); cp.append(t); cpm.append(pm)
                L += 1
                if lfr[t]:
                    c_term = True
                    break
                prev = (y, t)
                y = y + adds[t]; t = bisect_right(ends, y)
            vfin = pm; last_t = t
            if not exact_cache and len(pts) > st['maxdepth']:
                st['maxdepth'] = len(pts)
            if j == 0 and fallback:
                pass
            h = min(ce - x - 1, pm - g) + 1
            assert h >= 1
            out.append((x, h, L, t))
            st['bands'] += 1; st['own'] += own
            lit = (j == 0 and own == 1)
            st['lit'] += lit
            st['lanesteps'] += 0 if lit else own
            x += h
    return st, out


def main():
    ids = [int(a) for a in sys.argv[1:]]
    for i in ids:
        t0 = time.time()
        b = B.load(i)
        comps, ends, adds, lfr = build(b)
        res = {'id': i, 'n': b.n, 'comps': len(comps), 'pieces': len(ends)}
        ref, out_ref = sim(comps, ends, adds, lfr, exact_cache=True)
        res['p10'] = ref
        refc, out_refc = sim(comps, ends, adds, lfr, exact_cache=True, reset=True)
        res['p10_c'] = refc
        assert out_refc == out_ref
        for D in (0, 1, 2, 3, 4, 8, -1):
            for reset in (False, True):
                s, o = sim(comps, ends, adds, lfr, D=D, reset=reset)
                assert [(a, h, l) for a, h, l, _ in o] == [(a, h, l) for a, h, l, _ in out_ref], (i, D, reset)
                res[f'stair{D if D >= 0 else "INF"}{"_c" if reset else ""}'] = s
        res['sec'] = round(time.time() - t0, 2)
        print(json.dumps(res), flush=True)


if __name__ == '__main__':
    main()
