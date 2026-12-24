"""Generalised T1 check: right-end elimination is invariant under any positive row weighting that is constant
on arena cycles (g-invariant).  The orbit count of any exact quotient by a commuting involution T is such a
weighting (weight 1 per row of a pair, 2 per fixed row, in units of half-orbits).  Random weights in {1,2}
per cycle; compare trace, final node sequence and final widths (= weight sums of Open's final nodes).
usage: python3 weight_check.py ID...   (<= 8 ids)"""
import json
import sys

import numpy as np

import pq


def check(i, seed=7):
    b = pq.B.load(i)
    st, ln, by = b.runs()
    width, kind, byte, top, bot, m, thin_base, ntopdom = pq.build_arena(b.n, b.p, st, ln, by)
    N = len(width)
    pa, M = pq.positions(top, width)
    pb, _ = pq.positions(bot, width)
    a = np.zeros(N, np.int64); bb = np.zeros(N, np.int64)
    for u in top:
        a[u] = pa[u]
    for u in bot:
        bb[u] = pb[u]
    w = np.array(width, np.int64)
    nz = np.flatnonzero(w > 0)
    src = np.repeat(a[nz], w[nz]); dst = np.repeat(bb[nz], w[nz])
    off = np.arange(len(src)) - np.repeat(np.cumsum(w[nz]) - w[nz], w[nz])
    g = np.empty(M, np.int64)
    g[src + off] = dst + off
    gl = g.tolist()
    cyc = [-1] * M
    nc = 0
    for s0 in range(M):
        if cyc[s0] >= 0:
            continue
        x = s0
        while cyc[x] < 0:
            cyc[x] = nc
            x = gl[x]
        nc += 1
    rng = np.random.default_rng(seed + i)
    cw = rng.integers(1, 3, nc)                 # weight per cycle in {1,2}
    rw = cw[np.array(cyc, np.int64)]            # weight per position
    pre = np.concatenate(([0], np.cumsum(rw)))
    wt = [0] * N
    ok_top_bot = True
    for u in nz.tolist():
        t_ = int(pre[a[u] + w[u]] - pre[a[u]])
        b_ = int(pre[bb[u] + w[u]] - pre[bb[u]])
        ok_top_bot &= (t_ == b_)
        wt[u] = t_
    target = int(pre[m])
    total = int(pre[M])
    o = pq.replay(width, kind, top, bot, b.n)
    r = pq.replay(wt, kind, top, bot, total - target)
    trO, finO, wfO = o[2], o[3], o[4]
    trW, finW, wfW = r[2], r[3], r[4]
    # weight of each Open final node, from its row interval on the I-axis [0, m)
    acc = 0
    fin_w_ok = True
    for u in finO:
        fin_w_ok &= (int(pre[acc + wfO[u]] - pre[acc]) == wfW[u])
        acc += wfO[u]
    return dict(id=i, cycles=nc, weight_top_eq_bot=bool(ok_top_bot), steps_open=o[0]["steps"],
                steps_weighted=r[0]["steps"], trace_identical=(trO == trW), final_nodes_identical=(finO == finW),
                final_widths_are_weights=bool(fin_w_ok))


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]]
    assert len(ids) <= 8
    for i in ids:
        print(json.dumps(check(i)), flush=True)
