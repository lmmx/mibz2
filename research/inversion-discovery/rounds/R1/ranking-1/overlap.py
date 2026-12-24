"""Overlap of the two leading Open-frame visit removals (R1 RANKING-1, build-free; sa/lcp/tour = oracles):
  A = literal-streaks K=2 W0=2 skip-wiring dead rows (walk-parity realisation, anchors ignored)
  B = orbit-ruling-sets lazy-claim skipped visits, L=8, strand-sum upper bound (price.py semantics)
Both sets are rows of Open's retained set R (each retained row is one visit). Reports |A|, |B|, |A&B|, |A|B|."""
import json, sys
import numpy as np
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R1/orbit-ruling-sets")
import blocks as B
import ors

def masks(b, L=8):
    P = ors.prep(b)
    m = P["m"]; psiR, twin = P["psiR"], P["twin"]
    a0 = np.flatnonzero(P["start"]); ns = len(a0)
    lam = np.zeros(ns, np.int64); idx = np.arange(ns); cur = a0.copy()
    while len(idx):
        lam[idx] += 1; nxt = psiR[cur]; ok = twin[nxt]; idx = idx[ok]; cur = nxt[ok]
    Bm = np.zeros(m, bool)
    sel = np.flatnonzero(lam > L); idx = sel.copy(); cur = a0[sel].copy(); k = 0
    while len(idx):
        if k >= L:
            Bm[cur + 1] = True
        nxt = psiR[cur]; ok = twin[nxt] & (lam[idx] > k + 1); idx = idx[ok]; cur = nxt[ok]; k += 1
    mask = b.open_retained(); R = np.flatnonzero(mask)
    rank_of = np.full(b.n, -1, np.int64); rank_of[R] = np.arange(m)
    rows, t, lens = b.tour(mask)
    st, ln, by = b.runs(); width = np.repeat(ln, ln)
    lit = lens == 1
    skip = lit & (width[rows] >= 2) & (width[rows] <= 16) & (rows != b.p)
    J = np.zeros(m, bool); J[:-1] = lit[:-1] & skip[1:]
    Jl = J.tolist(); deadpos = []; j = 0
    while j < m:
        if Jl[j]:
            deadpos.append(j + 1); j += 2
        else:
            j += 1
    Am = np.zeros(m, bool); Am[rank_of[rows[np.array(deadpos, np.int64)]]] = True
    return dict(id=b.id if hasattr(b, "id") else None, m=m, A=int(Am.sum()), B=int(Bm.sum()),
                AB=int((Am & Bm).sum()), AorB=int((Am | Bm).sum()))

if __name__ == "__main__":
    for i in [int(x) for x in sys.argv[1:]]:
        r = masks(B.load(i)); r["id"] = i
        print(json.dumps(r), flush=True)
