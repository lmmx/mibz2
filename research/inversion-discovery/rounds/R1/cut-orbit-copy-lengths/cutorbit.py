"""R1 cut-orbit-copy-lengths: cut points of pi_R, backward-orbit work vs depth, copy coverage.

ANALYSIS ONLY (sa, lcp, T are oracles used to *measure*; the charged mechanism is described in
../cut-orbit-copy-lengths.md). Conventions = map/census-tour/census.py (forward return word):
  R = Open's retained rows (maximal L runs <= 16, plus p); R-order = row order on R, ranks a in [0,m).
  Tour = R by time; visit j at row trk[j]; word W(trk[j]) = T[t_j, t_{j+1}); psiR = forward first return.
  twin[a] (a < m-1): W(a) = W(a+1) and psiR(a+1) = psiR(a) + 1   (pair (a, a+1) co-travels one step).
  Cut set of pi_R as a self-map in R-order: B = {a : not twin[a]} U {m-1}  (|B| = P_1).
  lam(a) = min{k >= 0 : psiR^k(a) in B}   (hitting time = co-travel length of the pair (a, a+1)).
  Backward orbit of a break b: b, psiR^-1(b), ... (pair preimages) while the preimage pair is a twin pair
  mapping onto the current pair; s_b = length of the strand ending at b.  Work to depth D:
  W(D) = sum_b min(D, s_b + 1) pair-steps (each = 2 inverse evaluations + 1 adjacency/word test).
  Strand = maximal chain of twin pairs = maximal run of non-break visits in tour order (lower orbit);
  its upper orbit is the +1 translate, also consecutive in the tour.
Consumers simulated (exact, sequential over the tour):
  ideal(D): at a chased visit y, copy lam visits from whichever R-neighbour (y+1 via pair (y,y+1), or
            y-1 via pair (y-1,y)) was visited earlier in the tour, provided that pair's lam <= D
            (resolved by depth-D backward orbits); resume at the break row (known: the cut point).
            Needs per-row lam/end and the emission offset of ANY earlier row (per-visit records).
  starts:   copies begin only at strand-orbit START rows; a record (output offset) is written only when a
            strand orbit is entered by a chased visit; full depth (forward strand walks).
Usage: python3 cutorbit.py [ids...]   (default S12 of census-tour)
"""
from __future__ import annotations

import csv
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

S12 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387]
DEPTHS = [1, 2, 4, 8, 16, 32, 64, 128, 256, 1 << 30]
COSTS = "/home/user/mibz2/research/cost-map/results/block-costs.tsv"


def runs_of_true(x):
    d = np.diff(np.concatenate(([0], x.astype(np.int8), [0])))
    s = np.flatnonzero(d == 1)
    e = np.flatnonzero(d == -1)
    return s, e - s


def log2hist(v, nb=16):
    v = np.asarray(v, np.int64)
    v = v[v > 0]
    return np.bincount(np.minimum(np.floor(np.log2(v)).astype(int), nb - 1), minlength=nb).tolist()


def load_costs():
    out = {}
    with open(COSTS) as f:
        for r in csv.DictReader(f, delimiter="\t"):
            out[int(r["block"])] = r
    return out


def consumer_ideal(m, trk, jof, lam, cum, tl, D):
    """greedy copy consumer; returns dict of counts"""
    j = 0
    copies = 0
    saved = 0
    bytes_c = 0
    long_saved = 0
    dist = []
    lens = []
    while j < m:
        y = trk[j]
        best = 0
        src = -1
        if y < m - 1:
            l1 = lam[y]
            if 0 < l1 <= D and jof[y + 1] < j:
                best, src = l1, jof[y + 1]
        if y >= 1:
            l2 = lam[y - 1]
            if 0 < l2 <= D and jof[y - 1] < j and l2 > best:
                best, src = l2, jof[y - 1]
        if best:
            e = min(m, j + best)
            k = e - j
            copies += 1
            saved += k
            bytes_c += int(cum[e] - cum[j])
            long_saved += int((tl[j:e] > 16).sum())
            dist.append(int(cum[j] - cum[src]))
            lens.append(k)
            j = e
        else:
            j += 1
    return dict(copies=copies, saved=saved, bytes=bytes_c, long_saved=long_saved,
                dist_log2=log2hist(dist, 24), len_log2=log2hist(lens, 14))


def consumer_starts(m, trk, jof, lam, cum, tl, run_s, run_l):
    """copies only at strand-orbit start rows; records only at chased entries"""
    ns = len(run_s)
    lower_start = np.full(m, -1, np.int64)  # time -> strand id (lower orbit starts here)
    lower_start[run_s] = np.arange(ns)
    a0 = trk[run_s]
    ut = jof[a0 + 1]  # time of the upper orbit start
    upper_start = np.full(m, -1, np.int64)
    upper_start[ut] = np.arange(ns)
    rec = np.zeros(ns, bool)
    j = 0
    copies = saved = bytes_c = long_saved = 0
    dist = []
    lens = []
    rec_writes = 0
    events = 0
    while j < m:
        best = 0
        src = -1
        sids = []
        s1 = lower_start[j]
        if s1 >= 0:
            sids.append((s1, ut[s1]))
        s2 = upper_start[j]
        if s2 >= 0:
            sids.append((s2, run_s[s2]))
        for s, pt in sids:
            events += 1
            if rec[s] and pt < j and run_l[s] > best:
                best, src = int(run_l[s]), int(pt)
        if best:
            e = min(m, j + best)
            k = e - j
            copies += 1
            saved += k
            bytes_c += int(cum[e] - cum[j])
            long_saved += int((tl[j:e] > 16).sum())
            dist.append(int(cum[j] - cum[src]))
            lens.append(k)
            j = e
        else:
            for s, pt in sids:
                if not rec[s]:
                    rec[s] = True
                    rec_writes += 1
            j += 1
    return dict(copies=copies, saved=saved, bytes=bytes_c, long_saved=long_saved, rec_writes=rec_writes,
                start_events=events, dist_log2=log2hist(dist, 24), len_log2=log2hist(lens, 14))


def analyse(i, costs):
    T0 = time.time()
    b = B.load(i)
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    assert tt[0] == 0 and tr[0] == b.p
    trk = rank_of[tr]
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)
    ell = tl[jof]
    psiR = trk[(jof + 1) % m]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    st, ln, _ = b.runs()
    thin_runs = int((ln <= 16).sum())
    out = dict(id=i, n=n, m=m, r=int(len(st)), thin_runs=thin_runs,
               sealed_bands=int(costs[i]["bands"]), long_spells=int(costs[i]["long_spells"]))
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    cons = psiR[1:] == psiR[:-1] + 1
    twin = eqw & cons
    # maximal bands (census-tour definition) for comparison
    Lr = b.L[R]
    order = np.lexsort((R, Lr))
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    qn = qrank[psiR]
    out["maximal_bands"] = int(m - (eqw & (qn[1:] == qn[:-1] + 1)).sum())
    brk = np.ones(m, bool)
    brk[: m - 1] = ~twin
    out["cuts_P1"] = int(brk.sum())
    out["twin_pairs"] = int(twin.sum())
    # same thin run (row-adjacent) share of twin pairs
    rowadj = (R[1:] == R[:-1] + 1)
    out["twin_rowadjacent"] = int((twin & rowadj).sum())
    # lam via tour order
    bt = brk[trk]
    P = np.flatnonzero(bt)
    jj = np.arange(m)
    k = np.searchsorted(P, jj)
    nb = np.where(k < len(P), P[np.minimum(k, len(P) - 1)], P[0] + m)
    lam_t = nb - jj
    lam = lam_t[jof]
    # check recursion lam(a) = 1 + lam(psiR a) for twins
    tw_idx = np.flatnonzero(~brk)
    assert (lam[tw_idx] == 1 + lam[psiR[tw_idx]]).all()
    assert (lam[brk] == 0).all()
    # strands = runs of non-break in tour order (linear, as census-tour)
    run_s, run_l = runs_of_true(~bt)
    out["strands"] = int(len(run_s))
    out["strand_steps"] = int(run_l.sum())
    out["strand_len_log2"] = log2hist(run_l, 14)
    cum = np.concatenate(([0], np.cumsum(tl)))
    out["strand_bytes_mean"] = float((cum[run_s + run_l] - cum[run_s]).mean())
    # backward-orbit work vs depth: gaps before each break in tour order (cyclic)
    gaps = np.diff(np.concatenate(([P[-1] - m], P))) - 1  # non-break run length preceding each break
    W = {}
    Rs = {}
    for D in DEPTHS:
        W[str(D)] = int(np.minimum(D, gaps + 1).sum())
        Rs[str(D)] = int(np.minimum(D, gaps).sum())
    out["W_depth"] = W
    out["resolved_twins_depth"] = Rs
    # forward strand-walk work (full depth): sum (lam_s + 1) over strands + start detection over m rows
    out["walk_steps_forward"] = int((run_l + 1).sum())
    # consumers
    cons_out = {}
    for D in DEPTHS:
        cons_out[str(D)] = consumer_ideal(m, trk, jof, lam, cum, tl, D)
    out["ideal"] = cons_out
    out["starts"] = consumer_starts(m, trk, jof, lam, cum, tl, run_s, run_l)
    out["visits_long"] = int((tl > 16).sum())
    out["secs"] = round(time.time() - T0, 1)
    return out


def main():
    ids = [int(x) for x in sys.argv[1:]] or S12
    costs = load_costs()
    for i in ids:
        r = analyse(i, costs)
        print(json.dumps(r, default=int), flush=True)


if __name__ == "__main__":
    main()
