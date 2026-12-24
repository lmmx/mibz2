"""R1 cut-orbit-copy-lengths, part 3: starts-only consumer with a minimum copy length, plus the exact
interval-walk hop count of the strand constructor.

ANALYSIS ONLY. Conventions as cutorbit.py.
(1) starts(Lmin): copies begin only at strand-orbit START rows, only when lam_s >= Lmin; a record (output
    offset) is written only when a strand orbit is entered by a chased visit.
(2) exact interval walk: the constructor walks co-travelling GROUPS (maximal R-intervals of rows whose
    internal pairs are all twin AND reached together) instead of single pairs. Simulated literally:
    frontier = maximal runs of consecutive strand-START pairs; a hop maps a group [u, v] (v-u pairs) to
    [psiR(u), psiR(u) + (v-u)], then splits it at breaks (non-twin pairs); every surviving sub-group continues.
    A start pair adjacent to a moving group is NOT merged; hops = groups processed. The optimistic lower
    bound for ANY grouping (each non-trivial piece of pi_R touched once) is in cutorbit2.py.
Usage: python3 cutorbit3.py [ids...]   (default 23 distinct blocks)
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

S23 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387, 1, 34, 69, 110, 148, 184, 218, 255, 291, 332, 369]
LMINS = [1, 2, 3, 4, 6, 8, 12, 16, 24, 32]


def runs_of_true(x):
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def starts_consumer(m, trk, jof, cum, tl, run_s, run_l, lmin):
    ns = len(run_s)
    lower_start = np.full(m, -1, np.int64)
    lower_start[run_s] = np.arange(ns)
    a0 = trk[run_s]
    ut = jof[a0 + 1]
    upper_start = np.full(m, -1, np.int64)
    upper_start[ut] = np.arange(ns)
    rec = np.zeros(ns, bool)
    rl = run_l.tolist()
    rs = run_s.tolist()
    utl = ut.tolist()
    ls_l = lower_start.tolist()
    us_l = upper_start.tolist()
    longv = (tl > 16).astype(np.int64)
    clong = np.concatenate(([0], np.cumsum(longv)))
    j = 0
    copies = saved = bytes_c = long_saved = 0
    events = 0
    recw = 0
    while j < m:
        best = 0
        s1 = ls_l[j]
        s2 = us_l[j]
        if s1 >= 0:
            events += 1
            if rec[s1] and utl[s1] < j and rl[s1] >= lmin:
                best = rl[s1]
        if s2 >= 0:
            events += 1
            if rec[s2] and rs[s2] < j and rl[s2] >= lmin and rl[s2] > best:
                best = rl[s2]
        if best:
            e = min(m, j + best)
            copies += 1
            saved += e - j
            bytes_c += int(cum[e] - cum[j])
            long_saved += int(clong[e] - clong[j])
            j = e
        else:
            if s1 >= 0 and not rec[s1]:
                rec[s1] = True
                recw += 1
            if s2 >= 0 and not rec[s2]:
                rec[s2] = True
                recw += 1
            j += 1
    return dict(copies=copies, saved=saved, bytes=bytes_c, long_saved=long_saved, events=events, rec_writes=recw)


def interval_walk(m, twin, psiR, prev, merge=False):
    """exact group-walk hop count from strand starts (see module docstring)"""
    tw = np.zeros(m + 1, bool)
    tw[: m - 1] = twin
    predtw = np.zeros(m + 1, bool)
    pa = prev[: m - 1]
    okp = pa < m - 1
    tmp = np.zeros(m - 1, bool)
    tmp[okp] = twin[pa[okp]]
    predtw[: m - 1] = tmp & twin
    start = tw & ~predtw
    # initial groups: maximal runs of consecutive start pairs -> (u, k) rows u..u+k (k pairs)
    s, l = runs_of_true(start[:m])
    frontier = list(zip(s.tolist(), l.tolist()))
    hops = 0
    pair_steps = 0
    twl = tw
    while frontier:
        nxt = []
        for u, k in frontier:
            hops += 1
            pair_steps += k
            x = int(psiR[u])
            # image rows x..x+k; pairs x..x+k-1; keep twin pairs, split at breaks
            seg = twl[x : x + k]
            if not seg.any():
                continue
            ss, sl = runs_of_true(seg)
            for a, b2 in zip(ss.tolist(), sl.tolist()):
                nxt.append((x + a, b2))
        frontier = nxt
    return hops, pair_steps


def analyse(i):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    prev = trk[(jof - 1) % m]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    cons = psiR[1:] == psiR[:-1] + 1
    twin = eqw & cons
    brk = np.ones(m, bool)
    brk[: m - 1] = ~twin
    bt = brk[trk]
    run_s, run_l = runs_of_true(~bt)
    cum = np.concatenate(([0], np.cumsum(tl)))
    out = dict(id=i, n=n, m=m, long_visits=int((tl > 16).sum()), twin_pairs=int(twin.sum()), strands=int(len(run_s)))
    out["starts"] = {str(L): starts_consumer(m, trk, jof, cum, tl, run_s, run_l, L) for L in LMINS}
    h, ps = interval_walk(m, twin, psiR, prev, merge=False)
    out["iwalk_hops"] = h
    out["iwalk_pair_steps"] = ps
    out["secs"] = round(time.time() - T0, 1)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]] or S23
    for i in ids:
        print(json.dumps(analyse(i), default=int), flush=True)
