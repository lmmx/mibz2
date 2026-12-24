#!/usr/bin/env python3
"""P11.1 independent recount of the chunk-SPANNING lane schedule (the R4/R5 published-start design), own code:
chunks are contiguous row ranges holding >= X retained rows, cut at a comp boundary once full and inside a comp when
a comp alone overflows the room (a seed).  The frame cache persists across comps inside a chunk (row order, one lane).
A chunk starting mid-comp walks the band that straddles its seed fresh from the seed row (left extent by the left
margin, as R4's dl) and EMITS it; the previous chunk stops at that published start (its straddler walk is not paid).
If the seed row is itself a band start the seed lane's walk is that band (no straddler).  Paid = K x makespan."""
import sys, json, heapq
from bisect import bisect_right
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/principal/p11-scatter')
import blocks as B
import stair as S
from sched import makespan


def chunks_span(comps, X):
    chunks, cur, acc = [], [], 0
    for cs, ce in comps:
        if acc >= X and cur:
            chunks.append(cur); cur = []; acc = 0
        a = cs
        while a < ce:
            room = X - acc
            if room <= 0:
                chunks.append(cur); cur = []; acc = 0; room = X
            b = min(ce, a + room)
            cur.append((a, b, ce, a == cs)); acc += b - a; a = b
    if cur:
        chunks.append(cur)
    return chunks


def band_walk(ends, adds, lfr, x, x0, cy, cp, cpm, L, c_term, ce):
    """one P10 band at start x with the frame cache; returns (h, own, lanesteps, new state)"""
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
    if j == 0:
        x0 = x; g = 0; cy, cp, cpm = [], [], []; L = 0
        y = x; t = bisect_right(ends, y); pm = 1 << 62
    elif j == L and c_term:
        return min(ce - x - 1, cpm[L - 1] - g) + 1, 0, 0, (x0, cy, cp, cpm, L, c_term)
    else:
        del cy[j:]; del cp[j:]; del cpm[j:]
        yr = cy[j - 1] + g; tr = cp[j - 1]; pm = cpm[j - 1]; L = j
        y = yr + adds[tr]; t = bisect_right(ends, y)
    own = 0
    while True:
        own += 1
        pm = min(pm, ends[t] - y - 1 + g)
        cy.append(y - g); cp.append(t); cpm.append(pm); L += 1
        if lfr[t]:
            break
        y = y + adds[t]; t = bisect_right(ends, y)
    ls = 0 if (j == 0 and own == 1) else own
    return min(ce - x - 1, pm - g) + 1, own, ls, (x0, cy, cp, cpm, L, True)


def run_span(comps, ends, adds, lfr, X, starts):
    durs, seeds, saved, own_t = [], 0, 0, 0
    prev_last = None
    for ch in chunks_span(comps, X):
        x0, cy, cp, cpm, L, ct = 0, [], [], [], 0, False
        dur = 0; last_ls = 0
        a, b, ce, cs = ch[0]
        straddle_pub = False
        for k, (ua, ub, uce, ucs) in enumerate(ch):
            x = ua
            if k == 0 and not ucs:
                seeds += 1
                if ua not in starts:
                    # seed lane walks the straddler fresh from the seed row and emits it (left margin gives its start)
                    straddle_pub = True
                    x0, cy, cp, cpm, L, ct = ua, [], [], [], 0, False
                    h, own, ls, st = band_walk(ends, adds, lfr, ua, x0, cy, cp, cpm, L, ct, uce)
                    # a fresh walk from a mid-band row: lane-steps = own (never a literal shortcut: it is a seed walk)
                    x0, cy, cp, cpm, L, ct = st
                    dur += own; own_t += own
                    x = ua + h
            while x < ub:
                h, own, ls, st = band_walk(ends, adds, lfr, x, x0, cy, cp, cpm, L, ct, uce)
                x0, cy, cp, cpm, L, ct = st
                dur += ls; own_t += own; last_ls = ls
                x += h
        if straddle_pub and prev_last is not None and durs:
            durs[-1] -= prev_last; saved += prev_last     # previous chunk stops at the published start
        durs.append(dur); prev_last = last_ls
    return durs, own_t, seeds, saved


def main():
    ids = [int(a) for a in sys.argv[1:]]
    res = []
    for i in ids:
        b = B.load(i); comps, ends, adds, lfr = S.build(b)
        ref, out = S.sim(comps, ends, adds, lfr, exact_cache=True)
        starts = set(x for x, _, _, _ in out)
        r = {'id': i, 'native_ls': ref['lanesteps']}
        for X in (128, 256, 512, 1024):
            r[X] = run_span(comps, ends, adds, lfr, X, starts)
        res.append(r)
    tot = sum(r['native_ls'] for r in res)
    print(f'blocks {len(res)} native lane-steps {tot:,}')
    for X in (128, 256, 512, 1024):
        line = [f'X{X:<5d} chunks/blk {sum(len(r[X][0]) for r in res)/len(res):6.1f} seeds {sum(r[X][2] for r in res):5d} '
                f'sum-dur/native {sum(sum(r[X][0]) for r in res)/tot:.3f}']
        for K, W in ((8, 1), (8, 2), (16, 1), (16, 2)):
            pay = 0
            if W == 1:
                for r in res: pay += K * makespan(r[X][0], K)
            else:
                for a in range(0, len(res) - 1, 2):
                    p, q = res[a][X][0], res[a + 1][X][0]; mix = []
                    for k in range(max(len(p), len(q))):
                        if k < len(p): mix.append(p[k])
                        if k < len(q): mix.append(q[k])
                    pay += K * makespan(mix, K)
            line.append(f'K{K}W{W} {pay/tot:.3f}')
        print(' | '.join(line))


if __name__ == '__main__':
    main()
