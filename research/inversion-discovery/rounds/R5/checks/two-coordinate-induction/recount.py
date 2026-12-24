"""Independent recount (checker) of p_G, p_Q, P(QoG), P(GoQ), cells_D, cells_I, C/m on fresh blocks.
Built from scratch (not importing the inventor's code): I-rank via sort of LF over R, Psi via time order.
Oracles sa, lcp, T used only for word equality (counting). usage: python3 recount.py ID..."""
import sys, json, time
import numpy as np
sys.path.insert(0, '/home/user/mibz2/research/inversion-discovery/tools')
import blocks as B

def one(i):
    t0 = time.time()
    b = B.load(i); n = b.n
    mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    lf = b.lf()
    # I-rank: rank of LF(x) among LF(R)
    lfR = lf[R]; oI = np.argsort(lfR); Irk = np.empty(m, np.int64); Irk[oI] = np.arange(m)
    # Psi: next retained row in text time; time of row x = sa[x]
    t = b.sa[R].astype(np.int64); o = np.argsort(t)
    nxt = np.empty(m, np.int64); nxt[o] = np.roll(o, -1)      # D-rank -> D-rank of Psi
    wl = np.empty(m, np.int64); wl[o] = (np.roll(t[o], -1) - t[o]) % n
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)  # LCP of D-adjacent retained rows
    weq = (wl[:-1] == wl[1:]) & (lcpR >= wl[:-1])            # equal words on D-pair (a,a+1)
    G = Irk[nxt]                                             # D -> I
    links = nxt                                              # Q o G: D -> D
    Q = np.empty(m, np.int64); Q[Irk] = np.arange(m)          # I -> D
    gbrk = ~((G[1:] == G[:-1] + 1) & weq)
    pG = 1 + int(gbrk.sum())
    pQG = 1 + int((~((links[1:] == links[:-1] + 1) & weq)).sum())
    qbrk = Q[1:] != Q[:-1] + 1; pQ = 1 + int(qbrk.sum())
    # G o Q : I -> I, words of Q(j)
    GQ = G[Q]; wq = (Q[1:] == Q[:-1] + 1)
    weqI = np.zeros(m - 1, bool); a = Q[:-1]; ok = wq
    weqI[ok] = weq[a[ok]]
    pGQ = 1 + int((~((GQ[1:] == GQ[:-1] + 1) & weqI)).sum())
    # cells_D: G-breaks or Q-image breaks on D-pairs (Irk not consecutive)
    qimg = Irk[1:] != Irk[:-1] + 1
    cD = 1 + int((gbrk | qimg).sum())
    # cells_I: Q-breaks or G-image breaks on I-pairs
    Ginv = np.empty(m, np.int64); Ginv[G] = np.arange(m)
    gi_ok = (Ginv[1:] == Ginv[:-1] + 1)
    gi = np.ones(m - 1, bool); gi[gi_ok] = ~weq[Ginv[:-1][gi_ok]]
    cI = 1 + int((gi | qbrk).sum())
    lit = float(np.mean(wl == 1))
    return dict(id=i, n=n, m=m, pG=pG, pQ=pQ, pQG=pQG, pGQ=pGQ, cD=cD, cI=cI, C_m=round((cD + cI) / m, 4),
                pQG_m=round(pQG / m, 4), pG_m=round(pG / m, 4), pQ_m=round(pQ / m, 4), lit=round(lit, 3),
                B2=pQG <= pG + pQ - 1, cellsI_eq_PQG=cI == pQG, secs=round(time.time() - t0, 1))

if __name__ == '__main__':
    for i in map(int, sys.argv[1:]):
        print(json.dumps(one(i)), flush=True)
