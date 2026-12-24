#!/usr/bin/env python3
"""P11.1 independent paid lane-step count for lockstep SIMD lanes (K lanes, dynamic list scheduling in row order).
Schedules: (a) lanes own whole comps (cache reset per comp); (b) chunks of X retained rows, cache persistent inside a
chunk; a chunk not starting at a comp start first walks its straddling band fresh from the seed row (waste, re-emitted
by nobody) and counts one seed search.  W2 = two blocks' units interleaved in one lane group.
Paid = K x makespan (lane-steps; literal fresh bands finish in the scalar refill = 0 lane-steps, as R4/R5)."""
import sys, json, heapq
from bisect import bisect_right
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/principal/p11-scatter')
import blocks as B
import stair as S


def units_chunks(comps, X):
    out = []
    for cs, ce in comps:
        a = cs
        while a < ce:
            b = min(ce, a + X)
            out.append((a, b, ce, a == cs))
            a = b
    return out


def run(units, ends, adds, lfr):
    """P10 exact cache semantics inside each unit; returns per-unit lane-steps, total own, seeds"""
    durs = []; seeds = 0; own_tot = 0; waste = 0
    for (a, bnd, ce, cstart) in units:
        cy, cp, cpm = [], [], []; x0 = 0; L = 0; c_term = False
        dur = 0
        x = a
        if not cstart:
            seeds += 1
            # straddling band: fresh walk from a; its right end gives the first own start
            y = a; t = bisect_right(ends, y); pm = 1 << 62; ln = 0
            while True:
                ln += 1
                mg = ends[t] - y - 1
                pm = min(pm, mg)
                cy.append(y); cp.append(t); cpm.append(pm)
                if lfr[t]:
                    break
                y = y + adds[t]; t = bisect_right(ends, y)
            dur += ln; waste += ln
            x0 = a; L = len(cy); c_term = True
            x = a + min(ce - a - 1, pm) + 1
        while x < bnd:
            g = x - x0
            if L == 0 or cpm[0] < g:
                j = 0
            else:
                lo, hi = 0, L
                while lo < hi:
                    mid = (lo + hi) // 2
                    if cpm[mid] >= g: lo = mid + 1
                    else: hi = mid
                j = lo
            own = 0
            if j == 0:
                x0 = x; g = 0; cy, cp, cpm = [], [], []; L = 0; c_term = False
                y = x; t = bisect_right(ends, y); pm = 1 << 62
            elif j == L and c_term:
                x += min(ce - x - 1, cpm[L - 1] - g) + 1
                continue
            else:
                del cy[j:]; del cp[j:]; del cpm[j:]
                yr = cy[j - 1] + g; tr = cp[j - 1]; pm = cpm[j - 1]
                L = j; c_term = False
                y = yr + adds[tr]; t = bisect_right(ends, y)
            fresh = (j == 0)
            while True:
                own += 1
                mg = ends[t] - y - 1 + g
                pm = min(pm, mg)
                cy.append(y - g); cp.append(t); cpm.append(pm); L += 1
                if lfr[t]:
                    c_term = True; break
                y = y + adds[t]; t = bisect_right(ends, y)
            own_tot += own
            dur += 0 if (fresh and own == 1) else own
            x += min(ce - x - 1, pm - g) + 1
        durs.append(dur)
    return durs, own_tot, seeds, waste


def makespan(d, K):
    h = [0] * K
    for x in d:
        t = heapq.heappop(h); heapq.heappush(h, t + x)
    return max(h)


def main():
    ids = [int(a) for a in sys.argv[1:]]
    res = []
    for i in ids:
        b = B.load(i); comps, ends, adds, lfr = S.build(b)
        ref, _ = S.sim(comps, ends, adds, lfr, exact_cache=True)
        r = {'id': i, 'native_ls': ref['lanesteps'], 'native_own': ref['own'], 'm_rows': sum(ce - cs for cs, ce in comps)}
        d, o, s, w = run([(cs, ce, ce, True) for cs, ce in comps], ends, adds, lfr)
        r['comp'] = dict(dur=d, own=o, seeds=s, waste=w)
        for X in (64, 128, 256, 512):
            d, o, s, w = run(units_chunks(comps, X), ends, adds, lfr)
            r[f'X{X}'] = dict(dur=d, own=o, seeds=s, waste=w)
        res.append(r)
    tot_ls = sum(r['native_ls'] for r in res)
    print(f'blocks {len(res)} native lane-steps {tot_ls:,}')
    for key in ['comp', 'X64', 'X128', 'X256', 'X512']:
        line = [f'{key:5s} seeds {sum(r[key]["seeds"] for r in res):6,d} waste {sum(r[key]["waste"] for r in res):7,d} '
                f'sum-dur/native {sum(sum(r[key]["dur"]) for r in res) / tot_ls:.3f}']
        for K, W in ((8, 1), (8, 2), (16, 1), (16, 2)):
            tot = 0
            if W == 1:
                for r in res:
                    tot += K * makespan(r[key]['dur'], K)
            else:
                for a in range(0, len(res) - 1, 2):
                    x, y = res[a][key]['dur'], res[a + 1][key]['dur']; mix = []
                    for k in range(max(len(x), len(y))):
                        if k < len(x): mix.append(x[k])
                        if k < len(y): mix.append(y[k])
                    tot += K * makespan(mix, K)
            line.append(f'K{K}W{W} {tot / tot_ls:.3f}')
        print(' | '.join(line))
    json.dump([{k: (v if not isinstance(v, dict) else {kk: vv for kk, vv in v.items() if kk != 'dur'}) for k, v in r.items()} for r in res],
              open('sched24.json', 'w'))


if __name__ == '__main__':
    main()
