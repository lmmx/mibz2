#!/usr/bin/env python3
"""P11.1 register-only staircase: per band, only the last K own strict drops of the prefix-min are kept (vector
registers, branch-free blends); the scalar refill pushes them onto a tiny per-lane stack, with a LOST marker carrying
the deepest dropped value when the band had more than K own drops.  A restart that needs a lost point walks fresh.
Bands must equal P10 exactly (asserted).  Also records, per own lookup, how often a lane drops (push candidates)."""
import sys, json, time
from bisect import bisect_right
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/principal/p11-scatter')
import blocks as B
import stair as S


def sim_last(comps, ends, adds, lfr, K=1, reset=False):
    INF = 1 << 62
    st = dict(bands=0, own=0, lanesteps=0, fresh=0, partial=0, full=0, fallback=0, drops=0, pushed=0, markers=0,
              pops=0, maxstack=0, lit=0, clipped=0, restart_next_piece=0, restart_general=0)
    out = []
    x0 = 0; L = 0; c_term = False
    stack = []      # entries: (kind, d, v, yprev_frame, tprev, tpiece_at_d); kind 'P' point or 'M' marker (v only)
    v0 = None; vfin = None
    for (cs, ce) in comps:
        if reset:
            x0 = 0; L = 0; c_term = False; stack = []; v0 = None
        x = cs
        while x < ce:
            g = x - x0
            fallback = False
            if L == 0 or v0 < g:
                j = 0
            else:
                i0 = None
                for i in range(len(stack) - 1, -1, -1):       # pop from the top while v < g
                    if stack[i][2] < g:
                        i0 = i
                    else:
                        break
                if i0 is None:
                    j = L
                elif stack[i0][0] == 'M':
                    j = -1
                else:
                    j = stack[i0][1]
            if j == -1:
                fallback = True; j = 0
            own = 0
            if j == 0:
                st['fresh'] += 1; st['fallback'] += fallback
                st['pops'] += len(stack)
                x0 = x; g = 0; L = 0; c_term = False; stack = []; v0 = None
                y = x; t = bisect_right(ends, y); pm = INF; prev = None
            elif j == L and c_term:
                st['full'] += 1
                h = min(ce - x - 1, vfin - g) + 1
                assert h >= 1
                out.append((x, h, L)); st['bands'] += 1
                if h < ce - x and False:
                    pass
                x += h
                continue
            else:
                st['partial'] += 1
                e = stack[i0]
                # restart state at depth j: general form needs (yprev, tprev) at depth j-1;
                # unclipped successor (g == v_j + 1) lands on the start of the next original piece
                if g == e[2] + 1:
                    st['restart_next_piece'] += 1
                else:
                    st['restart_general'] += 1
                yr = e[3] + g; tr = e[4]
                pm = stack[i0 - 1][2] if i0 > 0 else v0
                st['pops'] += len(stack) - i0
                del stack[i0:]
                L = j; c_term = False
                y = yr + adds[tr]; t = bisect_right(ends, y)
                prev = (yr, tr)
            # own walk; keep last K drops (registers) + count + value before the oldest kept drop
            kept = []; ndrop = 0; pm_before = []
            while True:
                own += 1
                mg = ends[t] - y - 1 + g
                if mg < pm:
                    if L > 0:
                        ndrop += 1
                        kept.append(('P', L, mg, prev[0] - g, prev[1], t)); pm_before.append(pm)
                        if len(kept) > K:
                            kept.pop(0); pm_before.pop(0)
                    pm = mg
                if L == 0:
                    v0 = pm
                L += 1
                if lfr[t]:
                    c_term = True
                    break
                prev = (y, t)
                y = y + adds[t]; t = bisect_right(ends, y)
            st['drops'] += ndrop
            if ndrop > len(kept):
                stack.append(('M', None, pm_before[0], None, None, None)); st['markers'] += 1
            stack.extend(kept); st['pushed'] += len(kept)
            st['maxstack'] = max(st['maxstack'], len(stack))
            vfin = pm
            h = min(ce - x - 1, pm - g) + 1
            assert h >= 1
            st['clipped'] += (h == ce - x)
            out.append((x, h, L)); st['bands'] += 1; st['own'] += own
            lit = (j == 0 and own == 1)
            st['lit'] += lit; st['lanesteps'] += 0 if lit else own
            x += h
    return st, out


def main():
    for i in [int(a) for a in sys.argv[1:]]:
        t0 = time.time()
        b = B.load(i)
        comps, ends, adds, lfr = S.build(b)
        ref, oref = S.sim(comps, ends, adds, lfr, exact_cache=True)
        refc, _ = S.sim(comps, ends, adds, lfr, exact_cache=True, reset=True)
        inf, _ = S.sim(comps, ends, adds, lfr, D=-1)
        res = {'id': i, 'n': b.n, 'm_rows': sum(ce - cs for cs, ce in comps), 'pieces': len(ends), 'p10': ref, 'p10_c': refc,
               'stairINF': inf}
        base = [(a, h, l) for a, h, l, _ in oref]
        for K in (1, 2, 3):
            for reset in (False, True):
                s, o = sim_last(comps, ends, adds, lfr, K=K, reset=reset)
                assert o == base, (i, K, reset)
                res[f'last{K}{"_c" if reset else ""}'] = s
        res['sec'] = round(time.time() - t0, 2)
        print(json.dumps(res), flush=True)


if __name__ == '__main__':
    main()
