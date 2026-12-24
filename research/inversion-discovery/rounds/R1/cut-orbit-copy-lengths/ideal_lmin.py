"""Ideal offset-1 translation-copy consumer with a minimum copy length (upper bound on the family's coverage).

At ANY chased visit y, copy the remaining co-travel lam of pair (y, y+1) or (y-1, y) whose partner row was visited
earlier in the tour, if lam >= Lmin (cascade / mid-strand records assumed FREE). ANALYSIS ONLY.
Usage: python3 ideal_lmin.py [ids...] (default 23 distinct blocks). Prints one JSON line per block.
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

S23 = [47, 120, 194, 85, 5, 41, 359, 367, 305, 321, 399, 387, 1, 34, 69, 110, 148, 184, 218, 255, 291, 332, 369]
LMINS = [1, 2, 3, 4, 6, 8, 16]


def analyse(i):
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
    twin = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1]) & (psiR[1:] == psiR[:-1] + 1)
    brk = np.ones(m, bool)
    brk[: m - 1] = ~twin
    bt = brk[trk]
    P = np.flatnonzero(bt)
    jj = np.arange(m)
    k = np.searchsorted(P, jj)
    nb = np.where(k < len(P), P[np.minimum(k, len(P) - 1)], P[0] + m)
    lam = ((nb - jj)[jof]).tolist()
    cum = np.concatenate(([0], np.cumsum(tl)))
    clong = np.concatenate(([0], np.cumsum(tl > 16)))
    trl = trk.tolist()
    jl = jof.tolist()
    out = dict(id=i, m=m, n=n, long_visits=int((tl > 16).sum()))
    for L in LMINS:
        j = 0
        copies = saved = 0
        by = ls = 0
        while j < m:
            y = trl[j]
            best = 0
            if y < m - 1:
                l1 = lam[y]
                if l1 >= L and jl[y + 1] < j:
                    best = l1
            if y >= 1:
                l2 = lam[y - 1]
                if l2 >= L and l2 > best and jl[y - 1] < j:
                    best = l2
            if best:
                e = min(m, j + best)
                copies += 1
                saved += e - j
                by += int(cum[e] - cum[j])
                ls += int(clong[e] - clong[j])
                j = e
            else:
                j += 1
        out[str(L)] = dict(copies=copies, saved=saved, bytes=by, long_saved=ls)
    return out


if __name__ == "__main__":
    for i in [int(x) for x in sys.argv[1:]] or S23:
        print(json.dumps(analyse(i)), flush=True)
