"""R5 two-coordinate-induction, item 1: exact piece counts of G, Q and every alternating composition.

Analysis only (sa, lcp, T are ORACLES used to define the tour and word equality; nothing here is a
charged mechanism). Definitions (census-tour s1, open-structure s1.2):
  R = Open's retained rows (LIMIT 16 + primary); D(x) = row-order rank in R; I(x) = rank of x in R by
  (L[x], x) = rank of LF(x) among LF(R) in F order (thin-queue slot).
  Psi = Psi_R: forward first return of psi to R (next retained row in time).
  G = I o Psi o D^-1 (D -> I, bands);  Q = D o I^-1 (I -> D, thin queue, no word).
  Every alternating word in G, Q is one power of Psi in one coordinate pair:
    G(QG)^(k-1) = I Psi^k D^-1 (D->I);  (QG)^k = D Psi^k D^-1 (D->D);
    (GQ)^k = I Psi^k I^-1 (I->I);       Q(GQ)^k = D Psi^k I^-1 (I->D);  k = 0 gives Q^-1 / Q.
  Depth coordinates I_j(y) = rank of LF^j(y) among LF^j(R) = order by (T[t-j..t-1], row), j in DEPTHS
  (I_1 = I, I_0 = D):
  acquirable per row (not free), included to test whether deeper image orders shrink compositions.
Pieces (MathBridges.transPieces): 1 + #{domain-adjacent pairs u,v : pos(img(v)) != pos(img(u)) + 1
  or k-step output differs}. "lab" = with output equality (what a decoder needs); "tr" = translation only.
Common refinement: cells_D = pieces of the partition of D-space by G-pieces AND Q-images (thin runs);
  cells_I = pieces of I-space by G-images AND Q-pieces. Identities checked: P(QG) = cells_I,
  P(GQ) = cells_D (up to word-only coincidences, reported).
usage: python3 pieces.py OUT.jsonl ID [ID ...]
"""
import json
import sys
import time

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/tools")
import blocks as B  # noqa: E402

KS = [0, 1, 2, 3, 4, 8]
DEPTHS = [1, 2, 3, 4, 8]


class RMQ:
    def __init__(self, a):
        self.t = [a]
        k = 1
        while 2 * k <= len(a):
            prev = self.t[-1]
            self.t.append(np.minimum(prev[:-k], prev[k:]))
            k *= 2

    def q(self, lo, hi):
        """min over a[lo..hi] inclusive (arrays, lo <= hi)"""
        ln = hi - lo + 1
        lv = np.floor(np.log2(ln)).astype(np.int64)
        out = np.empty(len(lo), self.t[0].dtype)
        for v in np.unique(lv):
            s = lv == v
            tv = self.t[v]
            out[s] = np.minimum(tv[lo[s]], tv[hi[s] - (1 << v) + 1])
        return out


def setup(b):
    n = b.n
    mask = b.open_retained()
    R = np.flatnonzero(mask)
    m = len(R)
    rank_of = np.full(n, -1, np.int64)
    rank_of[R] = np.arange(m)
    tr, tt, tl = b.tour(mask)
    trk = rank_of[tr]                       # D-rank of the j-th visit
    jof = np.empty(m, np.int64)
    jof[trk] = np.arange(m)                 # tour index of D-rank a
    lcp = b.lcp.astype(np.int64)
    lcpR = np.minimum.reduceat(lcp[: R[-1] + 1], R[:-1] + 1)   # LCP(D-rank a, a+1), len m-1
    Lr = b.L[R]
    order = np.lexsort((R, Lr))             # order[j] = D-rank of I-rank j
    qrank = np.empty(m, np.int64)
    qrank[order] = np.arange(m)
    lf = b.lf()
    dep = {}
    cur = R.copy()
    for j in range(1, max(DEPTHS) + 1):
        cur = lf[cur]
        if j in DEPTHS:
            oj = np.argsort(cur, kind="stable")      # LF^j is injective: a strict order
            qj = np.empty(m, np.int64)
            qj[oj] = np.arange(m)
            dep[j] = (oj, qj)
    assert (dep[1][0] == order).all()                # I_1 = Open's I (thin-queue order)
    return dict(n=n, m=m, R=R, trk=trk, jof=jof, tt=tt, lcpR=lcpR, order=order, qrank=qrank,
                dep=dep, Lr=Lr)


def pieces_block(i):
    t0 = time.time()
    b = B.load(i)
    s = setup(b)
    n, m = s["n"], s["m"]
    trk, jof, tt = s["trk"], s["jof"], s["tt"]
    rmq = RMQ(s["lcpR"])
    dom_seq = {"D": np.arange(m)}
    img_pos = {"D": np.arange(m)}
    for j, (oj, qj) in s["dep"].items():
        nm = "I" if j == 1 else f"I{j}"
        dom_seq[nm] = oj
        img_pos[nm] = qj
    out = dict(id=i, n=n, m=m)
    res = {}
    brk = {}
    for k in KS:
        if k == 0:
            psik = np.arange(m)
            Lk = np.zeros(m, np.int64)
        else:
            psik = trk[(jof + k) % m]
            Lk = (tt[(jof + k) % m] - tt[jof]) % n
        for dn, seq in dom_seq.items():
            u, v = seq[:-1], seq[1:]
            lo, hi = np.minimum(u, v), np.maximum(u, v)
            if k > 0:
                lc = rmq.q(lo, hi - 1)
                weq = (Lk[u] == Lk[v]) & (lc >= Lk[u])
            else:
                weq = np.ones(m - 1, bool)
            for im, pos in img_pos.items():
                if k == 0 and dn == im:
                    continue
                tr_ok = pos[psik[v]] == pos[psik[u]] + 1
                un = tr_ok & weq
                res[f"{dn}->{im} k={k}"] = dict(lab=int(m - un.sum()), tr=int(m - tr_ok.sum()))
                if (dn, im, k) in (("D", "I", 1), ("I", "D", 0), ("D", "I", 0), ("D", "D", 1), ("I", "I", 1)):
                    brk[(dn, im, k)] = ~un
    out["pieces"] = res
    # common refinement (breaks as boolean arrays over adjacent pairs in each space)
    order, qrank = s["order"], s["qrank"]
    # D-space: G-breaks at (a, a+1); Q-image breaks at (a, a+1) = (D->I k=0) breaks (Q^-1 not translating)
    gD = brk[("D", "I", 1)]
    qD = brk[("D", "I", 0)]
    cells_D = int(1 + (gD | qD).sum())
    # I-space: Q-breaks at (j, j+1) = (I->D k=0); G-image breaks: G^-1 pieces.
    qI = brk[("I", "D", 0)]
    psi1 = trk[(jof + 1) % m]
    L1 = (tt[(jof + 1) % m] - tt[jof]) % n
    Ginv = np.empty(m, np.int64)
    Ginv[qrank[psi1]] = np.arange(m)        # Ginv[j] = D-rank a with G(a) = j
    u, v = Ginv[:-1], Ginv[1:]
    lo, hi = np.minimum(u, v), np.maximum(u, v)
    lc = rmq.q(lo, np.maximum(hi - 1, lo))
    weq = (L1[u] == L1[v]) & (lc >= L1[u]) & (hi > lo)
    gI = ~((v == u + 1) & weq)
    cells_I = int(1 + (gI | qI).sum())
    out["p_G"] = res["D->I k=1"]["lab"]
    out["p_Ginv"] = int(1 + gI.sum())
    out["p_Q"] = res["I->D k=0"]["tr"]
    out["p_Qinv"] = res["D->I k=0"]["tr"]
    out["cells_D"] = cells_D
    out["cells_I"] = cells_I
    out["P_QG"] = res["D->D k=1"]["lab"]
    out["P_GQ"] = res["I->I k=1"]["lab"]
    out["P_Phi"] = out["p_G"] + out["p_Q"]
    out["check_factor_bound"] = bool(out["P_QG"] <= out["p_G"] + out["p_Q"] - 1)
    # thin runs and maximal runs for reference
    st, ln, _ = b.runs()
    out["r"] = int(len(st))
    out["thin_runs"] = int((ln <= 16).sum())
    out["secs"] = round(time.time() - t0, 1)
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            o = pieces_block(i)
            f.write(json.dumps(o) + "\n")
            f.flush()
            print(json.dumps({k: o[k] for k in o if k != "pieces"}), flush=True)
