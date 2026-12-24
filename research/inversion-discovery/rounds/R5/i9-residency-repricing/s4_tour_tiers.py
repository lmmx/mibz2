#!/usr/bin/env python3
"""s4: i9 cache tier of the chase visits that each Links->Output mechanism removes (analysis model, not a price).
Open's chase reads link[D(x)] (u32, 16 per 64 B line) for every retained row x in tour order and stores one u16
code per visit into per-lane pages (32 codes per line). 12 lanes, 96 anchors at D-ranks (root + i*m/96) mod m,
segments taken in order, 32-step quanta round-robin (map/open-structure.md 1.7). Fully associative LRU stack
distance per access; tiers: <= 512 lines (32 KiB, L1), <= 4096 (256 KiB, L2), else L3 (incl. cold).
Validation: footprint-233.tsv (research/distillate/results) chase stage, loads+stores, block 1: miss@32KiB 0.3508,
miss@256KiB 0.1011; corpus 0.3763 / 0.1499.
Classes (ORACLE sa/lcp/T used for classification only):
  twin  : x with (x_prev, x) a twin in R-order (D-adjacent, equal word length, equal first byte, successor D+1)
          = the visits lazy claims / twins can skip (orbit-ruling-sets, #283)  [proxy: first byte, not full word]
  rep64 : x with an LCP-adjacent row (lcp >= 64) whose occurrence is EARLIER in time = visits inside >= 64 B
          repeats of an earlier occurrence (proxy for V5-D member visits)
  lit   : literal visits (word length 1) in thin runs of width >= 2 (skip-wiring candidates; dead set is a subset)
Price per visit by tier = rand_hop_mlp_open_l1/l2/l3 10T 0.67/1.33/4.45 (map/prices.md s4; i9p:4954-4968, these rows are
the decomposition of Open's own chase stage, calibrate_i9.py:901-904)."""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

P1, P2, P3 = 0.67, 1.33, 4.45

def stack_dist(s):
    """LRU stack distance (distinct lines since previous access to the same line); -1 for cold."""
    N = len(s)
    order = np.argsort(s, kind='stable')
    ss = s[order]
    prev = np.full(N, -1, np.int64)
    same = ss[1:] == ss[:-1]
    prev[order[1:][same]] = order[:-1][same]
    nxt = np.full(N, N + 1, np.int64)
    nxt[order[:-1][same]] = order[1:][same]
    # d_i = #{j in (prev_i, i) : nxt[j] > i}; offline BIT over j, insert points by nxt descending
    d = np.full(N, -1, np.int64)
    q = np.flatnonzero(prev >= 0)
    qi = q[np.argsort(-q, kind='stable')]
    pts = np.argsort(-nxt, kind='stable')
    tree = np.zeros(N + 1, np.int64)
    tl = tree.tolist(); nl = nxt.tolist(); pl = prev.tolist(); ptl = pts.tolist()
    k = 0
    res = {}
    for i in qi.tolist():
        while k < N and nl[ptl[k]] > i:
            j = ptl[k] + 1
            while j <= N:
                tl[j] += 1; j += j & -j
            k += 1
        def pref(x):
            r = 0
            while x > 0:
                r += tl[x]; x -= x & -x
            return r
        res[i] = pref(i) - pref(pl[i] + 1)   # j in [prev+1, i-1] -> indices prev+1..i-1 (1-based prev+2..i)
    d[list(res.keys())] = list(res.values())
    return d

def run(bid):
    t0 = time.time()
    b = B.load(bid)
    n, p = b.n, b.p
    R = b.open_retained()
    rows, t, lens = b.tour(R)                       # retained rows in time order (ORACLE sa for the tour order)
    m = len(rows)
    D = np.cumsum(R) - 1                            # D-rank of each retained row
    Dt = D[rows]                                    # D-rank per visit, in tour order
    pos = np.empty(m, np.int64); pos[Dt] = np.arange(m)  # tour position of each D-rank
    # anchors and segments
    root = int(D[p]); anc = np.unique((root + np.arange(96) * (m // 96)) % m)
    starts = np.sort(pos[anc])
    if starts[0] != 0:
        starts = np.concatenate(([0], starts))
    ends = np.append(starts[1:], m)
    segs = list(zip(starts.tolist(), ends.tolist()))
    # 12 lanes, 32-step quanta round-robin, next unstarted segment on finish
    lanes = [None] * 12; nextseg = 0; seq_pos = []; seq_lane = []
    cur = [0] * 12; end = [0] * 12
    for L in range(12):
        if nextseg < len(segs):
            cur[L], end[L] = segs[nextseg]; nextseg += 1; lanes[L] = True
    active = [l for l in range(12) if lanes[l]]
    while active:
        for L in list(active):
            e = min(cur[L] + 32, end[L])
            seq_pos.extend(range(cur[L], e)); seq_lane.extend([L] * (e - cur[L]))
            cur[L] = e
            if cur[L] >= end[L]:
                if nextseg < len(segs):
                    cur[L], end[L] = segs[nextseg]; nextseg += 1
                else:
                    active.remove(L)
    seq_pos = np.array(seq_pos, np.int64); seq_lane = np.array(seq_lane, np.int64)
    assert len(seq_pos) == m and len(np.unique(seq_pos)) == m
    link_line = Dt[seq_pos] >> 4                    # u32 links, 16 per line
    # code stores: per lane a fresh sequential page stream, 32 codes per line; ids disjoint from link lines
    cnt = np.zeros(12, np.int64); code_line = np.empty(m, np.int64)
    lane_vis = np.zeros(m, np.int64)
    for L in range(12):
        sel = np.flatnonzero(seq_lane == L)
        code_line[sel] = (1 << 40) + (L << 32) + (np.arange(len(sel)) >> 5)
    acc = np.empty(2 * m, np.int64); acc[0::2] = link_line; acc[1::2] = code_line
    d = stack_dist(acc)
    dl = d[0::2]                                    # loads
    def tiers(dd):
        cold = dd < 0
        l1 = (~cold) & (dd < 512); l2 = (~cold) & (dd >= 512) & (dd < 4096); l3 = cold | (dd >= 4096)
        return l1.mean(), l2.mean(), l3.mean()
    miss32_all = ((d < 0) | (d >= 512)).mean(); miss256_all = ((d < 0) | (d >= 4096)).mean()
    # classes, per visit in seq order
    vis_rows = rows[seq_pos]
    # twin: previous retained row in R-order (D-1) with equal word length, equal first byte, successor D-adjacent
    succD = np.empty(m, np.int64); succD[:-1] = Dt[1:]; succD[-1] = Dt[0]
    lenD = np.empty(m, np.int64); lenD[Dt] = lens
    sD = np.empty(m, np.int64); sD[Dt] = succD
    F = b.F(); fD = np.empty(m, np.int64); fD[Dt] = F[rows]
    twinD = np.zeros(m, bool)
    twinD[1:] = (lenD[1:] == lenD[:-1]) & (fD[1:] == fD[:-1]) & (sD[1:] == sD[:-1] + 1)
    twin = twinD[Dt[seq_pos]]
    # rep64: LCP-adjacent row with lcp >= 64 whose time is earlier
    sa = b.sa.astype(np.int64); lcp = b.lcp.astype(np.int64)
    x = vis_rows
    up = (x >= 1) & (lcp[x] >= 64) & (sa[np.maximum(x - 1, 0)] < sa[x])
    xn = np.minimum(x + 1, n - 1)
    dn = (x + 1 < n) & (lcp[xn] >= 64) & (sa[xn] < sa[x])
    rep64 = up | dn
    # lit: literal visit in a thin run of width >= 2
    st, ln, _ = b.runs(); wrow = np.repeat(ln, ln)
    lit = (lenD[Dt[seq_pos]] == 1) & (wrow[x] >= 2) & (wrow[x] <= 16)
    out = dict(id=bid, n=n, m=m, segs=len(segs), miss32_all=round(float(miss32_all), 4), miss256_all=round(float(miss256_all), 4))
    for name, mask in [('all', np.ones(m, bool)), ('twin', twin), ('rep64', rep64), ('lit', lit), ('rest', ~(twin | rep64))]:
        a, bb, c = tiers(dl[mask])
        price = P1 * a + P2 * bb + P3 * c
        out[name] = dict(share=round(float(mask.mean()), 4), L1=round(float(a), 4), L2=round(float(bb), 4), L3=round(float(c), 4), ns=round(float(price), 4))
    for name in ['twin', 'rep64', 'lit', 'rest']:
        out[name]['factor'] = round(out[name]['ns'] / out['all']['ns'], 4)
    out['secs'] = round(time.time() - t0, 1)
    return out

if __name__ == '__main__':
    for bid in map(int, sys.argv[1:]):
        print(json.dumps(run(bid)), flush=True)
