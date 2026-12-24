"""Implementable-source check: sources = only CHASED visits (copied rows are never touched, so never registered),
looked up only at the D-neighbours x-1, x+1 visible in the visitor's link line; copy length limited by the source's
consecutive chased run (log has rows only for chased visits) and by tour-time progress. Decision at every chased
visit (k0=1), theta=2. ANALYSIS ONLY."""
import sys, numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B
def run(i):
    b = B.load(i); n = b.n; mask = b.open_retained(); R = np.flatnonzero(mask); m = len(R)
    rank_of = np.full(n, -1, np.int64); rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask); trk = rank_of[tr]
    jof = np.empty(m, np.int64); jof[trk] = np.arange(m)
    ell = tl[jof]; psiR = trk[(jof + 1) % m]
    lcp = b.lcp.astype(np.int64); lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)
    eqw = (ell[:-1] == ell[1:]) & (lcpR >= ell[:-1]); twin1 = eqw & (psiR[1:] == psiR[:-1] + 1)
    s = np.zeros(m, bool); v = trk < m - 1; s[v] = twin1[trk[v]]
    ss = np.concatenate((s, s)).astype(np.int8); dd = np.diff(np.concatenate(([0], ss, [0])))
    st, en = np.flatnonzero(dd == 1), np.flatnonzero(dd == -1)
    h2 = np.zeros(2 * m, np.int64); pos = np.flatnonzero(ss)
    h2[pos] = en[np.repeat(np.arange(len(st)), en - st)] - pos
    hp = h2[:m][jof[: m - 1]].tolist() + [0]
    trkl = trk.tolist(); tll = tl.tolist()
    vt = [-1] * m          # tour time of a chased visit of D-rank a
    runend = [0] * (m + 1) # for chased time t: end (exclusive) of its consecutive chased run (filled lazily)
    chased_flag = bytearray(m)
    j = 0; copies = cv = cb = 0
    while j < m:
        x = trkl[j]; best = 0
        for y, hpair in ((x - 1, hp[x - 1] if x > 0 else 0), (x + 1, hp[x])):
            if 0 <= y < m and hpair > 0 and vt[y] >= 0:
                jp = vt[y]
                r = jp
                while r < j and chased_flag[r]: r += 1   # source's chased run (bounded by now)
                c = min(hpair, r - jp, j - jp)
                if c > best: best = c
        if best >= 2:
            copies += 1; cv += best; cb += sum(tll[j:j + best]); j += best
        else:
            vt[x] = j; chased_flag[j] = 1; j += 1
    return n, m, copies, cv, cb
if __name__ == "__main__":
    N = M = C = V = Bt = 0
    for i in map(int, sys.argv[1].split(",")):
        n, m, c, v, bb = run(i); N += n; M += m; C += c; V += v; Bt += bb; print(i, c, v / m, flush=True)
    print(f"NB_t2_k1 copies {C} visits/m {V/M:.4f} bytes/n {Bt/N:.4f} chased/m {(M-V)/M:.4f}")
