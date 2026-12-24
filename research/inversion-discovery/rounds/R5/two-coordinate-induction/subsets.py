"""R5 two-coordinate-induction, item 2c: the two-coordinate pair (G_A, Q_A) for smaller retained sets A in R.

For A in R (always containing the primary row p): Psi_A = forward first return to A; D_A = row rank in A;
I_A = rank in A by (L[x], x); G_A = I_A Psi_A D_A^-1 (Open's band map for retained set A), Q_A = D_A I_A^-1
(A's thin queue), Psi_A as D_A -> D_A. Pieces with output equality (oracle LCP), counting only.
usage: python3 subsets.py OUT.jsonl ID [ID ...]
"""
import json
import sys

import numpy as np

sys.path.insert(0, "/home/user/mibz2/research/inversion-discovery/rounds/R5/two-coordinate-induction")
import pieces as PC  # noqa: E402
B = PC.B


def pair(s, rmq, A):
    n, m = s["n"], s["m"]
    trk, tt, qrank = s["trk"], s["tt"], s["qrank"]
    pos = np.flatnonzero(A[trk])                 # tour positions of A-rows
    rows = trk[pos]                              # D-ranks (in R) of A-rows in tour order
    tim = tt[pos]
    k = len(rows)
    nxt = np.roll(rows, -1)
    wl = (np.roll(tim, -1) - tim) % n
    wl[wl == 0] = n
    dA = np.empty(m, np.int64)
    dA[np.flatnonzero(A)] = np.arange(k)          # D_A rank by D-rank
    iord = np.flatnonzero(A)[np.argsort(qrank[np.flatnonzero(A)], kind="stable")]   # A in I_A order (D-ranks)
    iA = np.empty(m, np.int64)
    iA[iord] = np.arange(k)
    succ = np.empty(m, np.int64)
    succ[rows] = nxt
    wlen = np.zeros(m, np.int64)
    wlen[rows] = wl
    dseq = np.flatnonzero(A)                      # A in D order
    u, v = dseq[:-1], dseq[1:]
    lc = rmq.q(u, v - 1)
    weq = (wlen[u] == wlen[v]) & (lc >= wlen[u])
    G_un = (iA[succ[v]] == iA[succ[u]] + 1) & weq
    P_un = (dA[succ[v]] == dA[succ[u]] + 1) & weq
    Q_un = iord[1:] == iord[:-1] + 0            # placeholder (replaced below)
    Q_un = dA[iord[1:]] == dA[iord[:-1]] + 1
    long_ = int((wl > 16).sum())
    return dict(size=int(k), p_GA=int(k - G_un.sum()), p_QA=int(k - Q_un.sum()), P_PsiA=int(k - P_un.sum()),
                long_visits=long_, mean_word=round(float(wl.mean()), 2))


def run(i):
    b = B.load(i)
    s = PC.setup(b)
    n, m = s["n"], s["m"]
    rmq = PC.RMQ(s["lcpR"])
    trk, jof, tt = s["trk"], s["jof"], s["tt"]
    ell = (tt[(jof + 1) % m] - tt[jof]) % n
    R = s["R"]
    st, ln, _ = b.runs()
    runid = np.repeat(np.arange(len(st)), ln)[R]
    head = np.ones(m, bool)
    head[1:] = runid[1:] != runid[:-1]
    pD = int(np.searchsorted(R, b.p))
    rng = np.random.default_rng(7 + i)
    fams = {"R (Open)": np.ones(m, bool), "non-literal rows": ell > 1, "long rows (>16 B)": ell > 16,
            "run heads": head, "random 1/2": rng.random(m) < 0.5}
    out = dict(id=i, m=m, n=n, fams={})
    for nm, A in fams.items():
        A = A.copy()
        A[pD] = True
        out["fams"][nm] = pair(s, rmq, A)
    return out


if __name__ == "__main__":
    dst = sys.argv[1]
    with open(dst, "w") as f:
        for i in map(int, sys.argv[2:]):
            f.write(json.dumps(run(i)) + "\n")
            f.flush()
    rows = [json.loads(l) for l in open(dst)]
    M = sum(r["m"] for r in rows)
    print(f"blocks {[r['id'] for r in rows]}  m = {M:,}")
    print(f"{'retained set A':20s} {'|A|/m':>7s} {'p(G_A)/|A|':>11s} {'p(Q_A)/|A|':>11s} {'P(Psi_A)/|A|':>13s} {'p(G_A)/m':>9s} {'long/|A|':>9s}")
    for nm in rows[0]["fams"]:
        c = [r["fams"][nm] for r in rows]
        k = sum(x["size"] for x in c)
        print(f"{nm:20s} {k / M:7.4f} {sum(x['p_GA'] for x in c) / k:11.4f} {sum(x['p_QA'] for x in c) / k:11.4f}"
              f" {sum(x['P_PsiA'] for x in c) / k:13.4f} {sum(x['p_GA'] for x in c) / M:9.4f} {sum(x['long_visits'] for x in c) / k:9.4f}")
