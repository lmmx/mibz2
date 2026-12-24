"""pieces of psiR conjugated to queue coordinates (q-rank -> q-rank), C233 (analysis only)"""
import sys, json
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
tot = dict(m=0, pairs=0, Pq=0, PR=0)
for i in B.ids():
    b = B.load(i); n = b.n
    mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    rank_of = np.full(n, -1, np.int64); rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask); trk = rank_of[tr]
    jof = np.empty(m, np.int64); jof[trk] = np.arange(m)
    ell = tl[jof]; psiR = trk[(jof + 1) % m]
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    order = np.lexsort((R, b.L[R])); qrank = np.empty(m, np.int64); qrank[order] = np.arange(m)
    # R-order pieces (P_1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1])
    PR = m - int((eqw & (psiR[1:] == psiR[:-1] + 1)).sum())
    # q-order: element j is row R[order[j]]; map phi(j) = qrank[psiR[order[j]]]
    a0, a1 = order[:-1], order[1:]
    phi = qrank[psiR[order]]
    lo, hi = np.minimum(a0, a1), np.maximum(a0, a1)
    # word equality between R-ranks lo < hi needs LCP over (R[lo], R[hi]] -> sparse table on lcpR
    t = [lcpR]; k = 1
    while 2 * k <= len(lcpR):
        t.append(np.minimum(t[-1][:-k], t[-1][k:])); k *= 2
    ln = hi - lo; lv = np.floor(np.log2(np.maximum(ln, 1))).astype(np.int64)
    mn = np.empty(len(lo), np.int64)
    for v in np.unique(lv):
        s = lv == v; tv = t[v]
        mn[s] = np.minimum(tv[lo[s]], tv[hi[s] - 1 - (1 << v) + 1])
    eqq = (ell[a0] == ell[a1]) & (mn >= ell[a0])
    Pq = m - int((eqq & (phi[1:] == phi[:-1] + 1)).sum())
    tot['m'] += m; tot['pairs'] += m - 1; tot['Pq'] += Pq; tot['PR'] += PR
print(json.dumps(tot), 'Pq/m', tot['Pq'] / tot['m'], 'PR/m', tot['PR'] / tot['m'])
