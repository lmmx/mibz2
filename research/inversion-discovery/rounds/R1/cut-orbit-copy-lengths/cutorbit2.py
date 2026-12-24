"""R1 cut-orbit-copy-lengths, part 2: band-space grouping bound and multi-offset strands.

ANALYSIS ONLY (oracles sa/lcp/T measure structure). Conventions as cutorbit.py.
(a) Interval ("band-space") walking: rows that co-travel form R-order intervals inside one piece of pi_R
    (maximal twin run). Walking a whole interval costs >= 1 hop; every twin pair is walked once, so
    hops >= #non-trivial pieces visited. Reported: twin pairs, non-trivial pieces (maximal runs of twin in
    R-order), mean pairs per piece, and per-depth: pieces of pi_R^k restricted to pairs alive at depth k
    is not needed -- the lower bound already shows whether grouping can share hops.
    Also the exact interval-walk hop count H: process strands grouped by (start time? no) -- we count
    H_pair = sum over strands (lam_s + 1) and H_grp = number of distinct (piece-run, step) units where a
    unit is a maximal set of R-consecutive twin pairs that are all at a strand step whose predecessor
    pairs are also R-consecutive twin pairs in one unit (or all starts). Computed by union of
    consecutive pairs (a, a+1), (a+1, a+2) both twin and with predecessors in one unit.
(b) Offsets d = 1..4: D_d(a) = W(a) = W(a+d) and psiR(a+d) = psiR(a) + d; lam_d = hitting time of not-D_d;
    strands_d = runs of D_d in tour order; walk_d = sum(lam_s + 1). Ideal multi-offset consumer: at a
    chased visit copy the longest co-travel among offsets +-d (d <= dmax) whose partner was visited earlier.
"""
from __future__ import annotations

import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/map/census-tour")
import blocks as B  # noqa: E402
from census import RMQ  # noqa: E402

S23 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387, 1, 34, 69, 110, 148, 184, 218, 255, 291, 332, 369]


def runs_of_true(x):
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def lam_from_breaks(brk, trk, jof, m):
    bt = brk[trk]
    P = np.flatnonzero(bt)
    jj = np.arange(m)
    k = np.searchsorted(P, jj)
    nb = np.where(k < len(P), P[np.minimum(k, len(P) - 1)], P[0] + m)
    return (nb - jj)[jof], bt


def analyse(i, dmax=4):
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
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    cum = np.concatenate(([0], np.cumsum(tl)))
    rmq = RMQ(lcpR)
    out = dict(id=i, n=n, m=m)
    lams = {}
    for d in range(1, dmax + 1):
        a = np.arange(m - d)
        mn = rmq.q(a, a + d - 1)
        Dd = (psiR[d:] == psiR[:-d] + d) & (ell[:-d] == ell[d:]) & (mn >= ell[:-d])
        brk = np.ones(m, bool)
        brk[: m - d] = ~Dd
        lam, bt = lam_from_breaks(brk, trk, jof, m)
        lams[d] = lam
        s, l = runs_of_true(~bt)
        out[f"d{d}"] = dict(pairs=int(Dd.sum()), strands=int(len(s)), walk=int((l + 1).sum()))
        if d == 1:
            twin = Dd
            # (a) grouping: non-trivial pieces = maximal runs of twin in R-order
            ps, pl = runs_of_true(twin)
            out["pieces_nontrivial"] = int(len(ps))
            out["pairs_per_piece_mean"] = float(pl.mean())
            out["pieces_width_hist_pairs"] = np.bincount(np.minimum(pl, 16), minlength=17)[1:].tolist()
            # exact grouped-walk units: pair a (twin) joins pair a+1 (twin) in one hop iff their predecessor
            # pairs are joined too, or both are strand starts.
            prev = trk[(jof - 1) % m]  # psiR^-1 as R-rank
            # predecessor pair of (a, a+1) is (prev[a], prev[a]+1) when it is a twin mapping onto it
            predtw = np.zeros(m - 1, bool)
            pa = prev[: m - 1]
            okp = pa < m - 1
            predtw[okp] = twin[pa[okp]] & (psiR[pa[okp] + 1] == psiR[pa[okp]] + 1)
            predtw &= twin
            # join[a] for consecutive twin pairs a, a+1 (indices into pairs 0..m-3)
            both = twin[:-1] & twin[1:]
            join = np.zeros(m - 2, bool)
            # both starts
            st0 = twin & ~predtw
            join |= both & st0[:-1] & st0[1:]
            # both continued, predecessors consecutive pairs (prev[a+1] == prev[a] + 1) -> same unit upstream
            cont = both & predtw[:-1] & predtw[1:] & (prev[1 : m - 1] == prev[: m - 2] + 1)
            join |= cont
            units = int(twin.sum() - join.sum())
            out["grouped_walk_units"] = units
            out["pair_walk_units"] = int(twin.sum())
    # ideal multi-offset consumer
    res = {}
    for dm in range(1, dmax + 1):
        j = 0
        copies = saved = by = 0
        while j < m:
            y = trk[j]
            best = 0
            for d in range(1, dm + 1):
                lam = lams[d]
                if y + d < m:
                    l1 = lam[y]
                    if l1 > best and jof[y + d] < j:
                        best = l1
                if y - d >= 0:
                    l2 = lam[y - d]
                    if l2 > best and jof[y - d] < j:
                        best = l2
            if best:
                e = min(m, j + int(best))
                copies += 1
                saved += e - j
                by += int(cum[e] - cum[j])
                j = e
            else:
                j += 1
        res[str(dm)] = dict(copies=copies, saved=int(saved), bytes=by)
    out["ideal_multi"] = res
    out["secs"] = round(time.time() - T0, 1)
    return out


if __name__ == "__main__":
    ids = [int(x) for x in sys.argv[1:]] or S23
    for i in ids:
        print(json.dumps(analyse(i), default=int), flush=True)
